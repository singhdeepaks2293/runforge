//! RunForge — lightweight Rust automation runner. Modes: serve / runner / cli / admin.
mod api;
mod db;
mod exec;
mod integrations;
mod runner;
mod ui;
mod util;
use db::*;
use serde_json::{json, Value};
use std::path::PathBuf;
use util::*;

fn arg(args: &[String], name: &str) -> Option<String> {
    args.windows(2).find(|w| w[0]==name).map(|w| w[1].clone())
}
fn has(args: &[String], name: &str) -> bool { args.iter().any(|a| a==name) }
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("serve");
    match cmd {
        "version" | "--version" | "-V" => println!("runforge 0.1.0"),
        "runner" => {
            let cfg = runner::RunnerConfig {
                server: arg(&args,"--server").or_else(|| std::env::var("RUNFORGE_URL").ok()).unwrap_or_else(|| "http://127.0.0.1:8080".into()),
                token: arg(&args,"--token").or_else(|| std::env::var("RUNFORGE_RUNNER_TOKEN").ok()).unwrap_or_default(),
                tags: arg(&args,"--tags").map(|t| t.split(',').map(|s| s.trim().to_string()).collect()).unwrap_or_default(),
                name: arg(&args,"--name").unwrap_or_else(|| "runner-1".into()),
                relay_listen: arg(&args,"--relay-listen").and_then(|v| v.parse().ok()),
            };
            if cfg.token.is_empty() { eprintln!("runner needs --token <enrollment token>"); std::process::exit(2); }
            if let Err(e) = runner::run_runner(cfg) { eprintln!("runner error: {e}"); std::process::exit(1); }
        }
        "cli" => std::process::exit(cli(&args[2..])),
        "admin" => std::process::exit(admin(&args[2..])),
        "serve" => serve(&args[2..]),
        other => { eprintln!("unknown command {other}\nusage: runforge serve [--no-ui] [--port N] [--data-dir D] [--bind A]\n       runforge runner --server URL --token T [--tags a,b] [--name N] [--relay-listen PORT]\n       runforge cli <projects|templates PID|runs|run PID TID|log RUN_ID|create-project NAME>\n       runforge admin create-user --data-dir D --username U --password P --role admin\n       runforge version"); std::process::exit(2); }
    }
}
fn bootstrap(state: &AppState) {
    let db = state.db.lock();
    let user_count: i64 = db.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0)).unwrap_or(0);
    if user_count == 0 {
        let username = std::env::var("RUNFORGE_ADMIN_USER").unwrap_or_else(|_| "admin".into());
        let (password, must_change) = match std::env::var("RUNFORGE_ADMIN_PASSWORD") {
            Ok(p) if !p.is_empty() => (p, 0),
            _ => ("admin".to_string(), 1),
        };
        let uid = id();
        let _ = db.execute("INSERT INTO users(id,username,password_hash,role,must_change,created) VALUES(?1,?2,?3,'admin',?4,?5)",
            rusqlite::params![uid, username, api::hash_password(&password), must_change, now()]);
        if must_change == 1 {
            eprintln!("[runforge] WARNING: default admin created ({username}/admin). Change the password immediately or set RUNFORGE_ADMIN_PASSWORD.");
        } else {
            eprintln!("[runforge] admin user '{username}' created from environment");
        }
        audit_conn(&db, "bootstrap", "user.create", &format!("user:{username}"), &json!({"role":"admin"}));
    }
    drop(db);
    if state.setting("key_canary").is_none() {
        state.set_setting("key_canary", &json!(encrypt(&state.master_key, "runforge-key-canary")));
    }
    if std::env::var("RUNFORGE_SEED_DEMO").map(|v| v=="1").unwrap_or(false) {
        let db = state.db.lock();
        let projects: i64 = db.query_row("SELECT COUNT(*) FROM projects", [], |r| r.get(0)).unwrap_or(0);
        if projects == 0 {
            let pid = id();
            let _ = db.execute("INSERT INTO projects(id,name,data_json,created,updated) VALUES(?1,'Demo','{}',?2,?2)", rusqlite::params![pid, now()]);
            let _ = db.execute("INSERT INTO entities(id,project_id,kind,name,data_json,created,updated) VALUES(?1,?2,'template','hello-shell',?3,?4,?4)",
                rusqlite::params![id(), pid, json!({"type":"shell","script":"echo hello from RunForge; date"}).to_string(), now()]);
            std::fs::create_dir_all(state.project_dir(&pid)).ok();
            eprintln!("[runforge] seeded demo project");
        }
    }
    // orphan reconciliation on startup
    let db = state.db.lock();
    let _ = db.execute("UPDATE runs SET status='unknown',finished=?1,summary_json=?2 WHERE status='running' AND lease_expiry>0 AND lease_expiry<?1",
        rusqlite::params![now(), json!({"error":"orphaned by restart; UNKNOWN, not replayed"}).to_string()]);
}
fn serve(args: &[String]) {
    let port: u16 = arg(args,"--port").and_then(|v| v.parse().ok())
        .or_else(|| std::env::var("RUNFORGE_PORT").ok().and_then(|v| v.parse().ok())).unwrap_or(8080);
    let bind = arg(args,"--bind").unwrap_or_else(|| "0.0.0.0".into());
    let data_dir = PathBuf::from(arg(args,"--data-dir")
        .or_else(|| std::env::var("RUNFORGE_DATA_DIR").ok()).unwrap_or_else(|| "./runforge-data".into()));
    let ui_enabled = !has(args,"--no-ui") && std::env::var("RUNFORGE_UI").map(|v| v!="off").unwrap_or(true);
    std::fs::create_dir_all(&data_dir).unwrap();
    let master_key = load_master_key(&data_dir);
    let db = open_db(&data_dir);
    let state = AppState { db: std::sync::Arc::new(DbLock::new(db)), data_dir: data_dir.clone(),
                           master_key: std::sync::Arc::new(master_key), ui_enabled, instance_id: id() };
    bootstrap(&state);
    exec::spawn_local_executor(state.clone());
    exec::spawn_scheduler(state.clone());
    println!("[runforge] serving on http://{}:{} ui={} data={} instance={}", bind, port, ui_enabled, data_dir.display(), state.instance_id);
    println!("[runforge] API docs: /api/openapi.json  (API-first; UI is only a client)");
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let listener = tokio::net::TcpListener::bind((bind.as_str(), port)).await.expect("bind failed");
        axum::serve(listener, api::router(state)).await.expect("server failed");
    });
}
fn admin(args: &[String]) -> i32 {
    if args.first().map(|s| s.as_str()) != Some("create-user") {
        eprintln!("usage: runforge admin create-user --data-dir D --username U --password P --role admin");
        return 2;
    }
    let data_dir = PathBuf::from(arg(args,"--data-dir").unwrap_or_else(|| "./runforge-data".into()));
    let username = arg(args,"--username").unwrap_or_default();
    let password = arg(args,"--password").or_else(|| std::env::var("RUNFORGE_ADMIN_PASSWORD").ok()).unwrap_or_default();
    let role = arg(args,"--role").unwrap_or_else(|| "admin".into());
    if username.is_empty() || password.len() < 8 { eprintln!("username + password>=8 required"); return 2; }
    std::fs::create_dir_all(&data_dir).ok();
    let db = open_db(&data_dir);
    match db.execute("INSERT INTO users(id,username,password_hash,role,created) VALUES(?1,?2,?3,?4,?5)",
        rusqlite::params![id(), username, api::hash_password(&password), role, now()]) {
        Ok(_) => { audit_conn(&db, "admin-cli", "user.create", &format!("user:{username}"), &json!({"role":role}));
                   println!("created user {username} role {role}"); 0 }
        Err(e) => { eprintln!("failed: {e}"); 1 }
    }
}
fn cli(args: &[String]) -> i32 {
    let base = std::env::var("RUNFORGE_URL").unwrap_or_else(|_| "http://127.0.0.1:8080".into());
    let token = std::env::var("RUNFORGE_TOKEN").unwrap_or_default();
    let call = |method: &str, path: &str, body: Option<Value>| -> Result<Value,String> {
        let agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(30))).build().new_agent();
        let url = format!("{}{}", base.trim_end_matches('/'), path);
        let mut resp = if method == "POST" {
            let mut req = agent.post(&url);
            if !token.is_empty() { req = req.header("Authorization", &format!("Bearer {token}")); }
            match body { Some(b) => req.header("Content-Type","application/json").send(b.to_string()), None => req.send("") }
        } else {
            let mut req = agent.get(&url);
            if !token.is_empty() { req = req.header("Authorization", &format!("Bearer {token}")); }
            req.call()
        }.map_err(|e| e.to_string())?;
        let text = resp.body_mut().read_to_string().unwrap_or_default();
        serde_json::from_str(&text).map_err(|_| text)
    };
    let result = match args.first().map(|s| s.as_str()) {
        Some("projects") => call("GET", "/api/projects", None),
        Some("create-project") => call("POST", "/api/projects", Some(json!({"name":args.get(1).cloned().unwrap_or_default()}))),
        Some("templates") => call("GET", &format!("/api/projects/{}/templates", args.get(1).cloned().unwrap_or_default()), None),
        Some("runs") => call("GET", "/api/runs", None),
        Some("run") => call("POST", &format!("/api/projects/{}/templates/{}/run", args.get(1).cloned().unwrap_or_default(), args.get(2).cloned().unwrap_or_default()), Some(json!({"inputs":{}}))),
        Some("log") => call("GET", &format!("/api/runs/{}/logs", args.get(1).cloned().unwrap_or_default()), None),
        _ => { eprintln!("usage: RUNFORGE_URL=.. RUNFORGE_TOKEN=.. runforge cli <projects|create-project NAME|templates PID|runs|run PID TID|log RUN_ID>"); return 2; }
    };
    match result {
        Ok(v) => { println!("{}", serde_json::to_string_pretty(&v).unwrap()); 0 }
        Err(e) => { eprintln!("error: {e}"); 1 }
    }
}
