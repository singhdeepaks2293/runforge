//! Execution engine: queue claim/fencing, executors, steps, workflows, scheduler.
use crate::db::*;
use crate::integrations;
use crate::util::*;
use rusqlite::params;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub fn run_json(db: &rusqlite::Connection, run_id: &str) -> Option<Value> {
    db.query_row("SELECT id,project_id,template_id,workflow_id,kind,status,inputs_json,summary_json,fencing_gen,claimed_by,parent_run_id,step_state_json,triggered_by,priority,created,started,finished FROM runs WHERE id=?1",
        params![run_id], |r| Ok(json!({
            "id":r.get::<_,String>(0)?,"project_id":r.get::<_,String>(1)?,
            "template_id":r.get::<_,Option<String>>(2)?,"workflow_id":r.get::<_,Option<String>>(3)?,
            "kind":r.get::<_,String>(4)?,"status":r.get::<_,String>(5)?,
            "inputs":serde_json::from_str::<Value>(&r.get::<_,String>(6)?).unwrap_or(json!({})),
            "summary":serde_json::from_str::<Value>(&r.get::<_,String>(7)?).unwrap_or(json!({})),
            "fencing_gen":r.get::<_,i64>(8)?,"claimed_by":r.get::<_,String>(9)?,
            "parent_run_id":r.get::<_,String>(10)?,
            "step_state":serde_json::from_str::<Value>(&r.get::<_,String>(11)?).unwrap_or(json!({})),
            "triggered_by":r.get::<_,String>(12)?,"priority":r.get::<_,i64>(13)?,
            "created":r.get::<_,i64>(14)?,"started":r.get::<_,i64>(15)?,"finished":r.get::<_,i64>(16)?,
        }))).ok()
}
pub fn log_line(state: &AppState, run_id: &str, stream: &str, line: &str) {
    let secrets = state.all_secret_values();
    let line = redact(line, &secrets);
    let db = state.db.lock();
    let seq: i64 = db.query_row("SELECT COALESCE(MAX(seq),0)+1 FROM run_logs WHERE run_id=?1", params![run_id], |r| r.get(0)).unwrap_or(1);
    let _ = db.execute("INSERT OR IGNORE INTO run_logs(run_id,seq,ts,stream,line) VALUES(?1,?2,?3,?4,?5)", params![run_id, seq, now(), stream, line]);
}
pub fn validate_survey(template: &Value, inputs: &Value) -> Result<Value, String> {
    let mut out = inputs.clone();
    if !out.is_object() { out = json!({}); }
    if let Some(survey) = template.get("survey").and_then(|v| v.as_array()) {
        for field in survey {
            let name = field.get("name").and_then(|v| v.as_str()).unwrap_or("");
            if name.is_empty() { continue; }
            let val = out.get(name).cloned().or_else(|| field.get("default").cloned());
            match val {
                None => { if field.get("required").and_then(|v| v.as_bool()).unwrap_or(false) { return Err(format!("survey field '{name}' is required")); } }
                Some(v) => {
                    if let Some(choices) = field.get("choices").and_then(|c| c.as_array()) {
                        if !choices.iter().any(|c| c == &v) { return Err(format!("survey field '{name}' not in choices")); }
                    }
                    if let Some(re) = field.get("regex").and_then(|c| c.as_str()) {
                        let s = v.as_str().map(|s| s.to_string()).unwrap_or_else(|| v.to_string());
                        let regex = regex::Regex::new(re).map_err(|e| format!("bad survey regex: {e}"))?;
                        if !regex.is_match(&s) { return Err(format!("survey field '{name}' fails regex")); }
                    }
                    if field.get("type").and_then(|t| t.as_str()) == Some("date") {
                        let s = v.as_str().unwrap_or("");
                        if s.len() != 10 || s.chars().nth(4) != Some('-') { return Err(format!("survey field '{name}' must be YYYY-MM-DD")); }
                    }
                    out[name] = v;
                }
            }
        }
    }
    Ok(out)
}
pub fn create_run(state: &AppState, pid: &str, template_id: Option<&str>, workflow_id: Option<&str>,
                  inputs: Value, triggered_by: &str, parent: &str, idempotency: Option<&str>) -> Result<Value, String> {
    // passive toggle
    {
        let db = state.db.lock();
        let proj: Option<String> = db.query_row("SELECT data_json FROM projects WHERE id=?1", params![pid], |r| r.get(0)).ok();
        let proj = proj.ok_or("project not found")?;
        let pd: Value = serde_json::from_str(&proj).unwrap_or(json!({}));
        if pd.get("passive").and_then(|v| v.as_bool()).unwrap_or(false) && triggered_by != "manual" {
            return Err("project is passive (execution disabled)".into());
        }
        if let Some(key) = idempotency {
            if let Ok(existing) = db.query_row("SELECT id FROM runs WHERE idempotency_key=?1", params![key], |r| r.get::<_,String>(0)) {
                return Ok(run_json(&db, &existing).unwrap());
            }
        }
    }
    let (kind, priority, mut inputs) = if let Some(tid) = template_id {
        let db = state.db.lock();
        let (_, tdata) = get_entity(&db, pid, "template", tid).ok_or("template not found")?;
        drop(db);
        let inputs = validate_survey(&tdata, &inputs)?;
        ("template", tdata.get("priority").and_then(|v| v.as_i64()).unwrap_or(0), inputs)
    } else if let Some(wid) = workflow_id {
        let db = state.db.lock();
        let (_, wdata) = get_entity(&db, pid, "workflow", wid).ok_or("workflow not found")?;
        drop(db);
        validate_workflow(&wdata)?;
        let mut inputs = inputs;
        inputs["_workflow_snapshot"] = wdata.clone();
        inputs["_workflow_version"] = wdata.get("version").cloned().unwrap_or(json!(1));
        ("workflow", 0, inputs)
    } else { return Err("template_id or workflow_id required".into()); };

    // job slicing
    let slices = if let Some(tid) = template_id {
        let db = state.db.lock();
        get_entity(&db, pid, "template", tid).and_then(|(_,d)| d.get("slices").and_then(|v| v.as_i64())).unwrap_or(1)
    } else { 1 };
    let run_id = id();
    {
        let db = state.db.lock();
        db.execute("INSERT INTO runs(id,project_id,template_id,workflow_id,kind,status,inputs_json,idempotency_key,parent_run_id,triggered_by,priority,created) VALUES(?1,?2,?3,?4,?5,'queued',?6,?7,?8,?9,?10,?11)",
            params![run_id, pid, template_id, workflow_id, kind, inputs.to_string(), idempotency, parent, triggered_by, priority, now()])
            .map_err(|e| e.to_string())?;
    }
    if slices > 1 {
        if let Some(tid) = template_id {
            for i in 0..slices {
                let mut sin = inputs.clone(); sin["_slice"] = json!(i); sin["_slices"] = json!(slices);
                let _ = create_run(state, pid, Some(tid), None, sin, "slice", &run_id, None);
            }
            let db = state.db.lock();
            let _ = db.execute("UPDATE runs SET status='running',started=?2,kind='slice_parent' WHERE id=?1", params![run_id, now()]);
        }
    }
    state.audit(triggered_by, "run.create", &format!("run:{run_id}"), &json!({"project_id":pid,"template_id":template_id,"workflow_id":workflow_id}));
    let db = state.db.lock();
    Ok(run_json(&db, &run_id).unwrap())
}
pub fn validate_workflow(w: &Value) -> Result<(), String> {
    let nodes = w.get("nodes").and_then(|v| v.as_array()).ok_or("workflow.nodes array required")?;
    let ids: Vec<&str> = nodes.iter().filter_map(|n| n.get("id").and_then(|v| v.as_str())).collect();
    if ids.len() != nodes.len() { return Err("every workflow node needs id".into()); }
    let edges = w.get("edges").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    for e in &edges {
        let from = e.get("from").and_then(|v| v.as_str()).unwrap_or("");
        let to = e.get("to").and_then(|v| v.as_str()).unwrap_or("");
        if !ids.contains(&from) || !ids.contains(&to) { return Err(format!("edge {from}->{to} references unknown node")); }
    }
    // cycle detection (DFS)
    fn dfs<'a>(node: &'a str, edges: &'a [Value], stack: &mut Vec<&'a str>, done: &mut Vec<&'a str>) -> bool {
        if stack.contains(&node) { return true; }
        if done.contains(&node) { return false; }
        stack.push(node);
        for e in edges { if e.get("from").and_then(|v| v.as_str()) == Some(node) {
            if dfs(e.get("to").and_then(|v| v.as_str()).unwrap_or(""), edges, stack, done) { return true; } } }
        stack.pop(); done.push(node); false
    }
    let mut done = Vec::new();
    for n in &ids { if dfs(n, &edges, &mut Vec::new(), &mut done) { return Err("workflow has a cycle".into()); } }
    Ok(())
}

/// Resolve template + variables + secrets into an execution payload (also sent to runners).
pub fn build_payload(state: &AppState, run: &Value) -> Result<Value, String> {
    let pid = run["project_id"].as_str().unwrap_or("");
    let tid = run["template_id"].as_str().ok_or("no template")?;
    let db = state.db.lock();
    let (tname, tdata) = get_entity(&db, pid, "template", tid).ok_or("template not found")?;
    let inputs = run["inputs"].clone();
    // variable precedence: inventory < variable groups < template < survey/runtime inputs
    let mut vars = Map::new();
    let mut inventory_data = json!({});
    if let Some(inv_ref) = tdata.get("inventory_id").and_then(|v| v.as_str()).or_else(|| tdata.get("inventory").and_then(|v| v.as_str())) {
        let found = get_entity(&db, pid, "inventory", inv_ref).or_else(|| find_entity_by_name(&db, pid, "inventory", inv_ref).map(|(_,n,d)| (n,d)));
        if let Some((_, inv)) = found {
            inventory_data = inv.clone();
            if let Some(v) = inv.get("vars").and_then(|v| v.as_object()) { for (k,val) in v { vars.insert(k.clone(), val.clone()); } }
        }
    }
    if let Some(groups) = tdata.get("variable_groups").and_then(|v| v.as_array()) {
        for g in groups {
            let gref = g.as_str().unwrap_or("");
            let found = get_entity(&db, pid, "variable_group", gref).or_else(|| find_entity_by_name(&db, pid, "variable_group", gref).map(|(_,n,d)| (n,d)));
            if let Some((_, gd)) = found {
                let src = gd.get("vars").cloned().unwrap_or(gd.clone());
                if let Some(v) = src.as_object() { for (k,val) in v { if k!="vars" { vars.insert(k.clone(), val.clone()); } } }
            }
        }
    }
    if let Some(v) = tdata.get("vars").and_then(|v| v.as_object()) { for (k,val) in v { vars.insert(k.clone(), val.clone()); } }
    if let Some(v) = inputs.as_object() { for (k,val) in v { if !k.starts_with('_') { vars.insert(k.clone(), val.clone()); } } }
    // secrets: secret_env {ENV: key_name}, key_id, keys[]
    let mut env = Map::new();
    let mut secret_values: Vec<String> = Vec::new();
    let resolve_key = |db: &rusqlite::Connection, kref: &str| -> Option<Value> {
        get_entity(db, pid, "key", kref).map(|(_,d)| d)
            .or_else(|| find_entity_by_name(db, pid, "key", kref).map(|(_,_,d)| d))
    };
    let key_secret = |kd: &Value| -> Option<String> {
        kd.get("secret").and_then(|v| v.as_str()).and_then(|s| if is_encrypted(s) { decrypt(&state.master_key, s) } else { Some(s.to_string()) })
    };
    if let Some(map) = tdata.get("secret_env").and_then(|v| v.as_object()) {
        for (env_name, kref) in map {
            if let Some(kd) = resolve_key(&db, kref.as_str().unwrap_or("")) {
                if let Some(secret) = key_secret(&kd) { env.insert(env_name.clone(), json!(secret.clone())); secret_values.push(secret); }
            }
        }
    }
    if let Some(kref) = tdata.get("key_id").and_then(|v| v.as_str()) {
        if let Some(kd) = resolve_key(&db, kref) {
            if let Some(secret) = key_secret(&kd) { env.insert("RF_KEY_SECRET".into(), json!(secret.clone())); secret_values.push(secret); }
            if let Some(u) = kd.get("username").and_then(|v| v.as_str()) { env.insert("RF_KEY_USERNAME".into(), json!(u)); }
            if let Some(pk) = kd.get("private_key").and_then(|v| v.as_str()) {
                let plain = if is_encrypted(pk) { decrypt(&state.master_key, pk).unwrap_or_default() } else { pk.to_string() };
                env.insert("RF_KEY_PRIVATE_KEY".into(), json!(plain.clone())); secret_values.push(plain);
            }
        }
    }
    // custom credential type injectors
    if let Some(ct_ref) = tdata.get("credential_type").and_then(|v| v.as_str()) {
        if let Some((_, ct)) = get_entity(&db, pid, "credential_type", ct_ref).or_else(|| find_entity_by_name(&db, pid, "credential_type", ct_ref).map(|(_,n,d)|(n,d))) {
            if let Some(injectors) = ct.get("injectors").and_then(|v| v.as_object()) {
                for (env_name, field) in injectors {
                    let fname = field.as_str().unwrap_or("");
                    if let Some(v) = vars.get(fname) { env.insert(env_name.clone(), v.clone()); }
                }
            }
        }
    }
    drop(db);
    // project files (text, capped) for runner transfer
    let mut files = Vec::new();
    let pdir = state.project_dir(pid);
    collect_files(&pdir, &pdir, &mut files, 5_000_000);
    Ok(json!({
        "run_id": run["id"], "project_id": pid, "template_name": tname, "template": tdata,
        "inputs": inputs, "vars": vars, "env": env, "inventory": inventory_data,
        "secrets": secret_values, "files": files, "step_state": run["step_state"],
        "project_dir": pdir.to_string_lossy(),
    }))
}
fn collect_files(base: &Path, dir: &Path, out: &mut Vec<Value>, budget: usize) {
    let mut total: usize = out.iter().map(|f| f["content"].as_str().unwrap_or("").len()).sum();
    if total > budget { return; }
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() { collect_files(base, &p, out, budget); }
            else if let Ok(content) = std::fs::read_to_string(&p) {
                total += content.len(); if total > budget { return; }
                if let Ok(rel) = p.strip_prefix(base) { out.push(json!({"path": rel.to_string_lossy(), "content": content})); }
            }
        }
    }
}
pub fn inventory_hosts(inv: &Value) -> Vec<Value> {
    // hosts: [{name,address,vars,tags,groups}] or {groups:{g:[hosts]}}
    let mut hosts = Vec::new();
    if let Some(arr) = inv.get("hosts").and_then(|v| v.as_array()) { hosts.extend(arr.clone()); }
    if let Some(groups) = inv.get("groups").and_then(|v| v.as_object()) {
        for (g, members) in groups {
            if let Some(arr) = members.as_array() { for h in arr {
                let mut h = h.clone();
                if h.is_string() { h = json!({"name": h}); }
                h["groups"] = json!([g]); hosts.push(h);
            } }
        }
    }
    hosts
}
pub fn render_inventory_ini(inv: &Value, limit: Option<&str>) -> String {
    if let Some(content) = inv.get("content").and_then(|v| v.as_str()) { return content.to_string(); }
    let mut out = String::new();
    let limit_set: Vec<&str> = limit.map(|l| l.split(',').collect()).unwrap_or_default();
    for h in inventory_hosts(inv) {
        let name = h.get("name").and_then(|v| v.as_str()).unwrap_or("host");
        if !limit_set.is_empty() && !limit_set.contains(&name) { continue; }
        out.push_str(name);
        if let Some(addr) = h.get("address").and_then(|v| v.as_str()) { out.push_str(&format!(" ansible_host={addr}")); }
        if let Some(vars) = h.get("vars").and_then(|v| v.as_object()) {
            for (k,v) in vars { out.push_str(&format!(" {}={}", k, v.as_str().map(|s| s.to_string()).unwrap_or_else(|| v.to_string()))); }
        }
        out.push('\n');
    }
    if out.is_empty() { out.push_str("localhost ansible_connection=local\n"); }
    out
}

pub type LogSink<'a> = &'a mut dyn FnMut(&str, &str);
pub struct ProcResult { pub code: i32, pub output: String, pub timed_out: bool, pub cancelled: bool }
pub fn run_process(cmd: &[String], cwd: &Path, env: &HashMap<String,String>, timeout_secs: u64,
                   secrets: &[String], sink: LogSink, cancel: &dyn Fn() -> bool) -> ProcResult {
    if cmd.is_empty() { return ProcResult{code:1, output:"empty command".into(), timed_out:false, cancelled:false}; }
    let mut command = Command::new(&cmd[0]);
    command.args(&cmd[1..]).current_dir(cwd).envs(env).stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    #[cfg(unix)] { use std::os::unix::process::CommandExt; command.process_group(0); }
    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => { let msg = format!("failed to start {}: {} (is it installed on this runner?)", cmd[0], e);
                    sink("stderr", &redact(&msg, secrets)); return ProcResult{code:127, output:msg, timed_out:false, cancelled:false}; }
    };
    let pid = child.id();
    let (tx, rx) = std::sync::mpsc::channel::<(String,String)>();
    for (stream, pipe) in [("stdout", child.stdout.take().map(|p| Box::new(p) as Box<dyn std::io::Read + Send>)),
                           ("stderr", child.stderr.take().map(|p| Box::new(p) as Box<dyn std::io::Read + Send>))] {
        if let Some(pipe) = pipe {
            let tx = tx.clone(); let stream = stream.to_string();
            std::thread::spawn(move || {
                for line in BufReader::new(pipe).lines() {
                    if let Ok(line) = line { let _ = tx.send((stream.clone(), line)); }
                }
            });
        }
    }
    drop(tx);
    let started = std::time::Instant::now();
    let mut output = String::new(); let mut timed_out = false; let mut cancelled = false;
    loop {
        while let Ok((stream, line)) = rx.try_recv() {
            let clean = redact(&line, secrets);
            output.push_str(&clean); output.push('\n');
            sink(&stream, &clean);
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                while let Ok((stream, line)) = rx.recv_timeout(std::time::Duration::from_millis(200)) {
                    let clean = redact(&line, secrets); output.push_str(&clean); output.push('\n'); sink(&stream, &clean);
                }
                return ProcResult{code: status.code().unwrap_or(1), output, timed_out, cancelled};
            }
            Ok(None) => {
                if cancel() { cancelled = true; kill_group(pid); let _ = child.wait(); return ProcResult{code:130, output, timed_out, cancelled}; }
                if timeout_secs > 0 && started.elapsed().as_secs() >= timeout_secs {
                    timed_out = true; kill_group(pid); let _ = child.wait(); return ProcResult{code:124, output, timed_out, cancelled};
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Err(e) => return ProcResult{code:1, output:format!("{output}\nwait error: {e}"), timed_out, cancelled},
        }
    }
}
pub fn kill_group(pid: u32) {
    #[cfg(unix)] {
        let _ = Command::new("kill").args(["-TERM", &format!("-{pid}")]).output();
        std::thread::sleep(std::time::Duration::from_millis(500));
        let _ = Command::new("kill").args(["-KILL", &format!("-{pid}")]).output();
    }
}
fn env_map(payload: &Value, extra: &HashMap<String,String>) -> HashMap<String,String> {
    let mut env: HashMap<String,String> = std::env::vars().collect();
    if let Some(vars) = payload["vars"].as_object() {
        for (k,v) in vars { env.insert(format!("RF_VAR_{}", k.to_uppercase()), v.as_str().map(|s| s.to_string()).unwrap_or_else(|| v.to_string())); }
    }
    if let Some(inputs) = payload["inputs"].as_object() {
        for (k,v) in inputs { if !k.starts_with('_') { env.insert(format!("RF_INPUT_{}", k.to_uppercase()), v.as_str().map(|s| s.to_string()).unwrap_or_else(|| v.to_string())); } }
    }
    if let Some(e) = payload["env"].as_object() {
        for (k,v) in e { env.insert(k.clone(), v.as_str().unwrap_or("").to_string()); }
    }
    env.insert("RUNFORGE_RUN_ID".into(), payload["run_id"].as_str().unwrap_or("").into());
    for (k,v) in extra { env.insert(k.clone(), v.clone()); }
    env
}
fn secrets_of(payload: &Value) -> Vec<String> {
    payload["secrets"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect()).unwrap_or_default()
}

/// Execute a payload (local executor and runner share this).
/// Returns (status, summary, step_state). fence_check called before each step.
pub fn execute_payload(payload: &Value, workdir: &Path, sink: LogSink, cancel: &dyn Fn() -> bool,
                       fence_check: &dyn Fn() -> bool,
                       approval_wait: &dyn Fn(&Value, LogSink) -> Result<bool,String>,
                       job_ref: &dyn Fn(&Value, LogSink) -> Result<bool,String>) -> (String, Value, Value) {
    let t = &payload["template"];
    let ttype = t.get("type").and_then(|v| v.as_str()).unwrap_or("shell");
    let secrets = secrets_of(payload);
    let timeout = t.get("timeout_secs").and_then(|v| v.as_u64()).unwrap_or(3600);
    std::fs::create_dir_all(workdir).ok();
    // materialize project files if workdir is a fresh runner dir
    if let Some(files) = payload["files"].as_array() {
        for f in files {
            if let (Some(path), Some(content)) = (f["path"].as_str(), f["content"].as_str()) {
                if let Some(target) = safe_join(workdir, path) {
                    if !target.exists() {
                        if let Some(p) = target.parent() { std::fs::create_dir_all(p).ok(); }
                        std::fs::write(&target, content).ok();
                    }
                }
            }
        }
    }
    if !fence_check() { sink("stderr", "fencing check failed before start; aborting"); return ("unknown".into(), json!({"error":"fence lost"}), payload["step_state"].clone()); }
    let executor = t.get("executor").and_then(|v| v.as_str()).unwrap_or("local");
    match executor {
        "docker" => return execute_docker(payload, workdir, sink, cancel, timeout),
        "kubernetes" => return execute_k8s(payload, sink, cancel, timeout),
        "ssh" => return execute_ssh(payload, sink, cancel, timeout),
        _ => {}
    }
    match ttype {
        "steps" => execute_steps(payload, workdir, sink, cancel, fence_check, approval_wait, job_ref),
        "ansible" => {
            let env = env_map(payload, &HashMap::new());
            if let Some(req) = t.get("galaxy_requirements").and_then(|v| v.as_str()) {
                sink("stdout", &format!("[runforge] ansible-galaxy install -r {req}"));
                let r = run_process(&["ansible-galaxy".into(),"install".into(),"-r".into(),req.into()], workdir, &env, 600, &secrets, sink, cancel);
                if r.code != 0 { return ("failed".into(), json!({"exit_code":r.code,"stage":"galaxy"}), json!({})); }
            }
            let limit = payload["inputs"].get("_limit").and_then(|v| v.as_str()).map(|s| s.to_string())
                .or_else(|| t.get("limit").and_then(|v| v.as_str()).map(|s| s.to_string()));
            let inv_path = workdir.join(format!(".rf-inventory-{}", payload["run_id"].as_str().unwrap_or("x")));
            let _ = write_0600(&inv_path, render_inventory_ini(&payload["inventory"], limit.as_deref()).as_bytes());
            let vars_path = workdir.join(format!(".rf-vars-{}.json", payload["run_id"].as_str().unwrap_or("x")));
            let _ = write_0600(&vars_path, payload["vars"].to_string().as_bytes());
            let mut cmd = vec!["ansible-playbook".to_string(),
                t.get("playbook").and_then(|v| v.as_str()).unwrap_or("site.yml").to_string(),
                "-i".into(), inv_path.to_string_lossy().to_string(),
                "--extra-vars".into(), format!("@{}", vars_path.to_string_lossy())];
            if let Some(f) = t.get("forks").and_then(|v| v.as_i64()) { cmd.push("--forks".into()); cmd.push(f.to_string()); }
            if let Some(l) = &limit { cmd.push("--limit".into()); cmd.push(l.clone()); }
            if let Some(tags) = t.get("tags").and_then(|v| v.as_str()) { cmd.push("--tags".into()); cmd.push(tags.into()); }
            if let Some(tags) = t.get("skip_tags").and_then(|v| v.as_str()) { cmd.push("--skip-tags".into()); cmd.push(tags.into()); }
            if t.get("check").and_then(|v| v.as_bool()).unwrap_or(false) { cmd.push("--check".into()); }
            if t.get("diff").and_then(|v| v.as_bool()).unwrap_or(false) { cmd.push("--diff".into()); }
            if let Some(st) = t.get("start_at_task").and_then(|v| v.as_str()) { cmd.push("--start-at-task".into()); cmd.push(st.into()); }
            let verbosity = t.get("verbosity").and_then(|v| v.as_i64()).unwrap_or(0);
            if verbosity > 0 { cmd.push(format!("-{}", "v".repeat(verbosity.min(4) as usize))); }
            if env.contains_key("RF_VAULT_PASSWORD") || t.get("vault_password_env").is_some() {
                let vp = workdir.join(".rf-vault-pass");
                let _ = write_0600(&vp, env.get("RF_VAULT_PASSWORD").cloned().unwrap_or_default().as_bytes());
                cmd.push("--vault-password-file".into()); cmd.push(vp.to_string_lossy().to_string());
            }
            if let Some(extra) = t.get("extra_args").and_then(|v| v.as_array()) {
                for a in extra { if let Some(s) = a.as_str() { cmd.push(s.into()); } }
            }
            sink("stdout", &format!("[runforge] {}", cmd.join(" ")));
            let r = run_process(&cmd, workdir, &env, timeout, &secrets, sink, cancel);
            let _ = std::fs::remove_file(&inv_path); let _ = std::fs::remove_file(&vars_path);
            let hosts = parse_ansible_recap(&r.output);
            let failed_hosts: Vec<String> = hosts.iter().filter(|(_,h)| h["failed"].as_i64().unwrap_or(0) > 0 || h["unreachable"].as_i64().unwrap_or(0) > 0).map(|(n,_)| n.clone()).collect();
            let status = if r.cancelled { "cancelled" } else if r.code == 0 { "success" } else { "failed" };
            (status.into(), json!({"exit_code":r.code,"hosts":hosts,"failed_hosts":failed_hosts,"timed_out":r.timed_out}), json!({}))
        }
        "terraform" | "tofu" => {
            let bin = if ttype=="tofu" { "tofu" } else { "terraform" };
            let mut env = env_map(payload, &HashMap::new());
            if let Some(vars) = payload["vars"].as_object() {
                for (k,v) in vars { env.insert(format!("TF_VAR_{k}"), v.as_str().map(|s| s.to_string()).unwrap_or_else(|| v.to_string())); }
            }
            let dir = t.get("working_dir").and_then(|v| v.as_str()).map(|d| workdir.join(d)).unwrap_or_else(|| workdir.to_path_buf());
            let action = payload["inputs"].get("action").and_then(|v| v.as_str())
                .or_else(|| t.get("action").and_then(|v| v.as_str())).unwrap_or("apply");
            // state reconcile before retry (never blind apply)
            if payload["inputs"].get("_resume").and_then(|v| v.as_bool()).unwrap_or(false) {
                sink("stdout", "[runforge] resume: refreshing state before retry");
                let _ = run_process(&[bin.into(),"refresh".into(),"-input=false".into()], &dir, &env, timeout, &secrets, sink, cancel);
            }
            let init = run_process(&[bin.into(),"init".into(),"-input=false".into()], &dir, &env, timeout, &secrets, sink, cancel);
            if init.code != 0 { return ("failed".into(), json!({"exit_code":init.code,"stage":"init"}), json!({})); }
            if let Some(ws) = t.get("workspace").and_then(|v| v.as_str()) {
                let _ = run_process(&[bin.into(),"workspace".into(),"select".into(),"-or-create".into(),ws.into()], &dir, &env, 120, &secrets, sink, cancel);
            }
            let mut cmd = vec![bin.to_string(), action.to_string(), "-input=false".into()];
            if action == "apply" || action == "destroy" { cmd.push("-auto-approve".into()); }
            sink("stdout", &format!("[runforge] {}", cmd.join(" ")));
            let r = run_process(&cmd, &dir, &env, timeout, &secrets, sink, cancel);
            (if r.cancelled {"cancelled"} else if r.code==0 {"success"} else {"failed"}.into(),
             json!({"exit_code":r.code,"action":action}), json!({}))
        }
        "python" => {
            let script = t.get("script").and_then(|v| v.as_str()).unwrap_or("");
            let file = t.get("file").and_then(|v| v.as_str());
            let env = env_map(payload, &HashMap::new());
            let cmd = if let Some(f) = file { vec!["python3".into(), f.into()] }
                else { let p = workdir.join(".rf-script.py"); let _ = std::fs::write(&p, script); vec!["python3".into(), p.to_string_lossy().to_string()] };
            let r = run_process(&cmd, workdir, &env, timeout, &secrets, sink, cancel);
            (if r.cancelled {"cancelled"} else if r.code==0 {"success"} else {"failed"}.into(), json!({"exit_code":r.code}), json!({}))
        }
        "powershell" => {
            let bin = if which("pwsh").is_some() { "pwsh" } else if which("powershell").is_some() { "powershell" } else {
                sink("stderr", "PowerShell not found on this runner (install pwsh); failing clearly");
                return ("failed".into(), json!({"exit_code":127,"error":"pwsh missing"}), json!({}));
            };
            let script = t.get("script").and_then(|v| v.as_str()).unwrap_or("");
            let env = env_map(payload, &HashMap::new());
            let r = run_process(&[bin.into(),"-NoProfile".into(),"-Command".into(),script.into()], workdir, &env, timeout, &secrets, sink, cancel);
            (if r.cancelled {"cancelled"} else if r.code==0 {"success"} else {"failed"}.into(), json!({"exit_code":r.code}), json!({}))
        }
        "adhoc" => {
            // ad-hoc command over inventory hosts via SSH, or local if no hosts
            let command = payload["inputs"].get("command").and_then(|v| v.as_str())
                .or_else(|| t.get("command").and_then(|v| v.as_str())).unwrap_or("uptime");
            let mut p2 = payload.clone(); p2["template"]["command"] = json!(command);
            execute_ssh(&p2, sink, cancel, timeout)
        }
        _ => { // shell
            let script = t.get("script").and_then(|v| v.as_str())
                .or_else(|| t.get("command").and_then(|v| v.as_str())).unwrap_or("echo hello from RunForge");
            let env = env_map(payload, &HashMap::new());
            sink("stdout", &format!("[runforge] sh -c {}", redact(script, &secrets)));
            let r = run_process(&["sh".into(),"-c".into(),script.into()], workdir, &env, timeout, &secrets, sink, cancel);
            (if r.cancelled {"cancelled"} else if r.code==0 {"success"} else {"failed"}.into(),
             json!({"exit_code":r.code,"timed_out":r.timed_out}), json!({}))
        }
    }
}
pub fn parse_ansible_recap(output: &str) -> Map<String, Value> {
    let mut hosts = Map::new();
    for line in output.lines() {
        if line.contains("ok=") && line.contains(':') {
            let (host, rest) = line.split_once(':').unwrap();
            let host = host.trim();
            if host.is_empty() || host.contains(' ') { continue; }
            let get = |k: &str| rest.split_whitespace().find(|p| p.starts_with(&format!("{k}=")))
                .and_then(|p| p.split('=').nth(1)).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
            hosts.insert(host.to_string(), json!({"ok":get("ok"),"changed":get("changed"),"unreachable":get("unreachable"),"failed":get("failed"),"skipped":get("skipped")}));
        }
    }
    hosts
}
fn execute_docker(payload: &Value, workdir: &Path, sink: LogSink, cancel: &dyn Fn() -> bool, timeout: u64) -> (String, Value, Value) {
    let t = &payload["template"];
    if which("docker").is_none() {
        sink("stderr", "Docker executor: docker binary not found on this runner; failing clearly");
        return ("failed".into(), json!({"exit_code":127,"error":"docker missing"}), json!({}));
    }
    let image = t.get("image").and_then(|v| v.as_str()).unwrap_or("alpine:3");
    let script = t.get("script").and_then(|v| v.as_str()).or_else(|| t.get("command").and_then(|v| v.as_str())).unwrap_or("echo hello");
    let name = format!("runforge-{}", payload["run_id"].as_str().unwrap_or("x"));
    let mut cmd = vec!["docker".into(),"run".into(),"--rm".into(),"--name".into(),name.clone(),
        "--cap-drop".into(),"ALL".into(),"--security-opt".into(),"no-new-privileges".into()];
    if let Some(mem) = t.get("memory").and_then(|v| v.as_str()) { cmd.push("--memory".into()); cmd.push(mem.into()); }
    if let Some(cpus) = t.get("cpus").and_then(|v| v.as_str()) { cmd.push("--cpus".into()); cmd.push(cpus.into()); }
    if t.get("network").and_then(|v| v.as_str()) == Some("none") { cmd.push("--network".into()); cmd.push("none".into()); }
    cmd.push("-v".into()); cmd.push(format!("{}:/work", workdir.display()));
    cmd.push("-w".into()); cmd.push("/work".into());
    let env = env_map(payload, &HashMap::new());
    for (k,_) in env.iter().filter(|(k,_)| k.starts_with("RF_")) { cmd.push("-e".into()); cmd.push(k.clone()); }
    cmd.push(image.into()); cmd.push("sh".into()); cmd.push("-c".into()); cmd.push(script.into());
    sink("stdout", &format!("[runforge] docker run {image} (no privileged, cap-drop ALL, no socket mount)"));
    let secrets = secrets_of(payload);
    let cancelled = AtomicBool::new(false);
    let r = run_process(&cmd, workdir, &env, timeout, &secrets, sink, &|| { if cancel() { cancelled.store(true, Ordering::SeqCst); let _ = Command::new("docker").args(["stop",&name]).output(); true } else { false } });
    (if r.cancelled {"cancelled"} else if r.code==0 {"success"} else {"failed"}.into(), json!({"exit_code":r.code,"image":image}), json!({}))
}
fn execute_k8s(payload: &Value, sink: LogSink, cancel: &dyn Fn() -> bool, timeout: u64) -> (String, Value, Value) {
    let t = &payload["template"];
    if which("kubectl").is_none() {
        sink("stderr", "Kubernetes executor: kubectl not found on this runner; failing clearly");
        return ("failed".into(), json!({"exit_code":127,"error":"kubectl missing"}), json!({}));
    }
    let ns = t.get("namespace").and_then(|v| v.as_str()).unwrap_or("default");
    let image = t.get("image").and_then(|v| v.as_str()).unwrap_or("alpine:3");
    let script = t.get("script").and_then(|v| v.as_str()).unwrap_or("echo hello");
    let job = format!("runforge-{}", &payload["run_id"].as_str().unwrap_or("x")[..12.min(payload["run_id"].as_str().unwrap_or("x").len())]);
    let manifest = format!(r#"apiVersion: batch/v1
kind: Job
metadata: {{name: {job}, namespace: {ns}}}
spec:
  ttlSecondsAfterFinished: 300
  template:
    spec:
      restartPolicy: Never
      serviceAccountName: {sa}
      containers:
      - name: run
        image: {image}
        imagePullPolicy: {pull}
        command: ["sh","-c",{script_json}]
        securityContext: {{allowPrivilegeEscalation: false, capabilities: {{drop: ["ALL"]}}}}
"#,
        sa = t.get("service_account").and_then(|v| v.as_str()).unwrap_or("default"),
        pull = t.get("pull_policy").and_then(|v| v.as_str()).unwrap_or("IfNotPresent"),
        script_json = serde_json::to_string(script).unwrap());
    let tmp = std::env::temp_dir().join(format!("{job}.yaml"));
    let _ = std::fs::write(&tmp, &manifest);
    let env: HashMap<String,String> = std::env::vars().collect();
    let secrets = secrets_of(payload);
    let apply = run_process(&["kubectl".into(),"apply".into(),"-f".into(),tmp.to_string_lossy().to_string()], Path::new("/tmp"), &env, 120, &secrets, sink, cancel);
    if apply.code != 0 { return ("failed".into(), json!({"exit_code":apply.code,"stage":"apply"}), json!({})); }
    let wait = run_process(&["kubectl".into(),"wait".into(),"--for=condition=complete".into(),format!("job/{job}"),"-n".into(),ns.into(),format!("--timeout={}s", timeout)], Path::new("/tmp"), &env, timeout+30, &secrets, sink, cancel);
    let _ = run_process(&["kubectl".into(),"logs".into(),format!("job/{job}"),"-n".into(),ns.into()], Path::new("/tmp"), &env, 60, &secrets, sink, &|| false);
    if cancel() { let _ = Command::new("kubectl").args(["delete","job",&job,"-n",ns]).output(); return ("cancelled".into(), json!({}), json!({})); }
    (if wait.code==0 {"success"} else {"failed"}.into(), json!({"job":job,"namespace":ns}), json!({}))
}
fn execute_ssh(payload: &Value, sink: LogSink, cancel: &dyn Fn() -> bool, timeout: u64) -> (String, Value, Value) {
    let t = &payload["template"];
    let command = t.get("command").and_then(|v| v.as_str()).or_else(|| t.get("script").and_then(|v| v.as_str())).unwrap_or("uptime");
    let mut hosts = inventory_hosts(&payload["inventory"]);
    if let Some(limit) = payload["inputs"].get("_limit").and_then(|v| v.as_str()) {
        let set: Vec<&str> = limit.split(',').collect();
        hosts.retain(|h| set.contains(&h["name"].as_str().unwrap_or("")));
    }
    if hosts.is_empty() { hosts.push(json!({"name":"localhost","address":"127.0.0.1"})); }
    // canary batching: max_percentage or rank (batch size)
    let batch_size = if let Some(pct) = t.get("max_percentage").and_then(|v| v.as_f64()) {
        ((hosts.len() as f64 * pct / 100.0).ceil() as usize).max(1)
    } else if let Some(rank) = t.get("rank").and_then(|v| v.as_u64()) { (rank as usize).max(1) } else { hosts.len() };
    let user = t.get("ssh_user").and_then(|v| v.as_str()).unwrap_or("");
    let host_key = t.get("host_key_policy").and_then(|v| v.as_str()).unwrap_or("strict");
    let env = env_map(payload, &HashMap::new());
    let secrets = secrets_of(payload);
    let mut summary_hosts = Map::new(); let mut failed_hosts = Vec::new();
    for (bi, batch) in hosts.chunks(batch_size).enumerate() {
        sink("stdout", &format!("[runforge] batch {} ({} nodes)", bi+1, batch.len()));
        for h in batch {
            if cancel() { return ("cancelled".into(), json!({"hosts":summary_hosts,"failed_hosts":failed_hosts}), json!({})); }
            let name = h["name"].as_str().unwrap_or("host").to_string();
            let addr = h.get("address").and_then(|v| v.as_str()).unwrap_or(&name).to_string();
            let target = if user.is_empty() { addr.clone() } else { format!("{user}@{addr}") };
            let mut cmd = vec!["ssh".into(),"-o".into(),"BatchMode=yes".into(),"-o".into(),"ConnectTimeout=10".into()];
            cmd.push("-o".into()); cmd.push(format!("StrictHostKeyChecking={}", if host_key=="accept-new" {"accept-new"} else {"yes"}));
            if let Some(key) = env.get("RF_KEY_PRIVATE_KEY") {
                let kp = std::env::temp_dir().join(format!("rf-key-{}", payload["run_id"].as_str().unwrap_or("x")));
                let _ = write_0600(&kp, key.as_bytes());
                cmd.push("-i".into()); cmd.push(kp.to_string_lossy().to_string());
            }
            cmd.push(target); cmd.push(command.into());
            sink("stdout", &format!("[runforge] ssh {name}: {}", redact(command, &secrets)));
            let r = run_process(&cmd, Path::new("/tmp"), &env, timeout, &secrets, sink, cancel);
            let ok = r.code == 0;
            summary_hosts.insert(name.clone(), json!({"ok":if ok{1}else{0},"failed":if ok{0}else{1},"unreachable":if r.code==255{1}else{0},"changed":0}));
            if !ok { failed_hosts.push(name); }
        }
        if !failed_hosts.is_empty() && !t.get("keepgoing").and_then(|v| v.as_bool()).unwrap_or(false) {
            sink("stderr", "[runforge] batch failed; stopping canary rollout");
            break;
        }
    }
    (if failed_hosts.is_empty() {"success"} else {"failed"}.into(),
     json!({"hosts":summary_hosts,"failed_hosts":failed_hosts}), json!({}))
}

fn execute_steps(payload: &Value, workdir: &Path, sink: LogSink, cancel: &dyn Fn() -> bool,
                 fence_check: &dyn Fn() -> bool,
                 approval_wait: &dyn Fn(&Value, LogSink) -> Result<bool,String>,
                 job_ref: &dyn Fn(&Value, LogSink) -> Result<bool,String>) -> (String, Value, Value) {
    let t = &payload["template"];
    let steps = t.get("steps").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let secrets = secrets_of(payload);
    let mut state = payload["step_state"].clone();
    if !state.is_object() { state = json!({}); }
    let completed: Vec<i64> = state.get("completed").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_i64()).collect()).unwrap_or_default();
    let mut outputs: Map<String,Value> = state.get("outputs").and_then(|v| v.as_object()).cloned().unwrap_or_default();
    let mut any_failed = false;
    for (idx, step) in steps.iter().enumerate() {
        if completed.contains(&(idx as i64)) { sink("stdout", &format!("[runforge] step {} already completed (checkpoint), skipping", idx+1)); continue; }
        if cancel() { return ("cancelled".into(), json!({"failed_step":idx}), state); }
        if !fence_check() { sink("stderr", "fencing/lease lost before step; killing and marking UNKNOWN"); return ("unknown".into(), json!({"error":"fence lost","failed_step":idx}), state); }
        let name = step.get("name").and_then(|v| v.as_str()).unwrap_or("step");
        let stype = step.get("type").and_then(|v| v.as_str()).unwrap_or("command");
        sink("stdout", &format!("[runforge] step {}/{}: {} ({})", idx+1, steps.len(), name, stype));
        let retries = step.get("retries").and_then(|v| v.as_i64()).unwrap_or(0);
        let timeout = step.get("timeout_secs").and_then(|v| v.as_u64()).unwrap_or(3600);
        let mut attempt = 0; let mut ok = false; let mut output = String::new(); let mut ambiguous = false;
        loop {
            attempt += 1;
            let mut extra = HashMap::new();
            for (k,v) in &outputs { extra.insert(format!("RF_OUT_{}", k.to_uppercase()), v.as_str().unwrap_or("").to_string()); }
            let env = env_map(payload, &extra);
            let (step_ok, step_out, step_amb) = match stype {
                "command" | "script" => {
                    let script = step.get("command").and_then(|v| v.as_str()).or_else(|| step.get("script").and_then(|v| v.as_str())).unwrap_or("true");
                    let interp = step.get("interpreter").and_then(|v| v.as_str()).unwrap_or("sh");
                    let cmd = if interp=="python" || interp=="python3" { vec!["python3".into(),"-c".into(),script.into()] }
                              else if interp=="pwsh" { vec!["pwsh".into(),"-NoProfile".into(),"-Command".into(),script.into()] }
                              else { vec!["sh".into(),"-c".into(),script.into()] };
                    let r = run_process(&cmd, workdir, &env, timeout, &secrets, sink, cancel);
                    (r.code==0, r.output, r.timed_out)
                }
                "http" => {
                    let method = step.get("method").and_then(|v| v.as_str()).unwrap_or("GET");
                    let url = step.get("url").and_then(|v| v.as_str()).unwrap_or("");
                    let headers: Vec<(String,String)> = step.get("headers").and_then(|v| v.as_object())
                        .map(|o| o.iter().map(|(k,v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect()).unwrap_or_default();
                    let allow_private = step.get("allow_private").and_then(|v| v.as_bool()).unwrap_or(false);
                    match http_send(method, url, &headers, step.get("body").and_then(|v| v.as_str()), allow_private) {
                        Ok((status, body)) => { sink("stdout", &format!("HTTP {status} {}", redact(&body.chars().take(2000).collect::<String>(), &secrets)));
                            ((200..300).contains(&status), body, false) }
                        Err(e) => { sink("stderr", &format!("HTTP error: {e}")); (false, e, method != "GET") }
                    }
                }
                "delay" => { let secs = step.get("seconds").and_then(|v| v.as_u64()).unwrap_or(1);
                    sink("stdout", &format!("delay {secs}s"));
                    for _ in 0..secs { if cancel() { break; } std::thread::sleep(std::time::Duration::from_secs(1)); }
                    (true, String::new(), false) }
                "approval" => match approval_wait(step, sink) { Ok(v) => (v, String::new(), false), Err(e) => { sink("stderr",&e); (false, e, false) } },
                "job_ref" | "template" => match job_ref(step, sink) { Ok(v) => (v, String::new(), false), Err(e) => { sink("stderr",&e); (false, e, false) } },
                "sql" => {
                    let dbpath = step.get("database").and_then(|v| v.as_str()).unwrap_or("");
                    let query = step.get("query").and_then(|v| v.as_str()).unwrap_or("SELECT 1");
                    match rusqlite::Connection::open(workdir.join(dbpath)) {
                        Ok(conn) => {
                            let mut stmt = match conn.prepare(query) { Ok(s)=>s, Err(e)=>{ sink("stderr",&e.to_string()); return ("failed".into(), json!({"failed_step":idx}), state); } };
                            let cols = stmt.column_count();
                            let rows = stmt.query_map([], |row| {
                                let mut vals = Vec::new();
                                for i in 0..cols { vals.push(row.get::<_,rusqlite::types::Value>(i).map(|v| format!("{:?}",v)).unwrap_or_default()); }
                                Ok(vals.join(" | "))
                            });
                            match rows { Ok(rows) => { let mut out=String::new(); for r in rows.flatten() { sink("stdout",&r); out.push_str(&r); out.push('\n'); } (true,out,false) }
                                         Err(e) => { sink("stderr",&e.to_string()); (false,e.to_string(),false) } }
                        }
                        Err(e) => (false, e.to_string(), false),
                    }
                }
                "integration" => match integrations::run_integration(step, payload, sink) { Ok(v)=>(v,String::new(),false), Err(e)=>{sink("stderr",&e);(false,e,false)} },
                _ => { sink("stderr", &format!("unknown step type {stype}")); (false, String::new(), false) }
            };
            ok = step_ok; output = step_out; ambiguous = step_amb;
            if ok || attempt > retries { break; }
            let idempotent = step.get("idempotent").and_then(|v| v.as_bool()).unwrap_or(false);
            if ambiguous && !idempotent && stype=="http" {
                sink("stderr", "ambiguous HTTP side effect; not retrying (UNKNOWN semantics)");
                break;
            }
            sink("stdout", &format!("[runforge] retrying step {} (attempt {})", name, attempt+1));
        }
        // KV capture: regex with named groups or key=value lines
        if let Some(cap) = step.get("capture").and_then(|v| v.as_str()) {
            if let Ok(re) = regex::Regex::new(cap) {
                if let Some(caps) = re.captures(&output) {
                    for name in re.capture_names().flatten() {
                        if let Some(m) = caps.name(name) { outputs.insert(name.to_string(), json!(m.as_str())); }
                    }
                }
            }
        }
        if step.get("capture_kv").and_then(|v| v.as_bool()).unwrap_or(false) {
            for line in output.lines() {
                if let Some((k,v)) = line.split_once('=') {
                    let k = k.trim();
                    if !k.is_empty() && k.chars().all(|c| c.is_alphanumeric() || c=='_') { outputs.insert(k.to_string(), json!(v.trim())); }
                }
            }
        }
        state["outputs"] = Value::Object(outputs.clone());
        if ok {
            let mut comp = completed.clone();
            // recompute from state to include earlier in this execution
            if let Some(a) = state.get("completed").and_then(|v| v.as_array()) { comp = a.iter().filter_map(|x| x.as_i64()).collect(); }
            if !comp.contains(&(idx as i64)) { comp.push(idx as i64); }
            state["completed"] = json!(comp);
            state["failed_step"] = Value::Null;
        } else {
            any_failed = true;
            state["failed_step"] = json!(idx);
            if ambiguous && stype=="http" && !step.get("idempotent").and_then(|v| v.as_bool()).unwrap_or(false) {
                return ("unknown".into(), json!({"failed_step":idx,"error":"ambiguous side effect"}), state);
            }
            if let Some(handler) = step.get("error_handler").and_then(|v| v.as_str()) {
                if let Some(hstep) = steps.iter().find(|s| s.get("name").and_then(|v| v.as_str())==Some(handler)) {
                    sink("stdout", &format!("[runforge] running error handler '{handler}'"));
                    if let Some(cmd) = hstep.get("command").and_then(|v| v.as_str()) {
                        let env = env_map(payload, &HashMap::new());
                        let _ = run_process(&["sh".into(),"-c".into(),cmd.into()], workdir, &env, timeout, &secrets, sink, cancel);
                    }
                }
            }
            if !step.get("keepgoing").and_then(|v| v.as_bool()).unwrap_or(false) {
                return ("failed".into(), json!({"failed_step":idx,"outputs":outputs}), state);
            }
        }
    }
    (if any_failed {"failed"} else {"success"}.into(), json!({"outputs":outputs}), state)
}

/// Finish a run: status, summary, hosts registry, notifications, audit, S3 offload.
pub fn finish_run(state: &AppState, run_id: &str, fencing: i64, status: &str, summary: Value, step_state: Value) {
    let secrets = state.all_secret_values();
    let summary = redact_json(&summary, &secrets);
    let (pid, triggered) = {
        let db = state.db.lock();
        let updated = db.execute("UPDATE runs SET status=?1,summary_json=?2,step_state_json=?3,finished=?4,lease_expiry=0 WHERE id=?5 AND fencing_gen=?6",
            params![status, summary.to_string(), step_state.to_string(), now(), run_id, fencing]).unwrap_or(0);
        if updated == 0 {
            eprintln!("[runforge] finish_run rejected for {run_id}: stale fencing gen {fencing}");
            return;
        }
        // hosts registry
        let pid: String = db.query_row("SELECT project_id FROM runs WHERE id=?1", params![run_id], |r| r.get(0)).unwrap_or_default();
        if let Some(hosts) = summary.get("hosts").and_then(|v| v.as_object()) {
            for (host, h) in hosts {
                let failed = h["failed"].as_i64().unwrap_or(0); let unreach = h["unreachable"].as_i64().unwrap_or(0);
                let changed = h["changed"].as_i64().unwrap_or(0);
                let outcome = if unreach>0 {"unreachable"} else if failed>0 {"failed"} else if changed>0 {"changed"} else {"ok"};
                let _ = db.execute("INSERT INTO hosts_registry(project_id,host,last_outcome,ok,changed,failed,unreachable,last_seen) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)
                    ON CONFLICT(project_id,host) DO UPDATE SET last_outcome=?3,ok=?4,changed=?5,failed=?6,unreachable=?7,last_seen=?8",
                    params![pid, host, outcome, h["ok"].as_i64().unwrap_or(0), changed, failed, unreach, now()]);
            }
        }
        let triggered: String = db.query_row("SELECT triggered_by FROM runs WHERE id=?1", params![run_id], |r| r.get(0)).unwrap_or_default();
        (pid, triggered)
    };
    log_line(state, run_id, "stdout", &format!("[runforge] run {status}"));
    state.audit(&triggered, "run.finish", &format!("run:{run_id}"), &json!({"status":status,"project_id":pid}));
    integrations::enqueue_notifications(state, run_id, &pid, status, &summary);
    // S3 log offload
    if let Some(bucket) = state.setting("s3_log_bucket").and_then(|v| v.as_str().map(|s| s.to_string())) {
        let st = state.clone(); let rid = run_id.to_string();
        std::thread::spawn(move || { integrations::s3_offload(&st, &rid, &bucket); });
    }
    // slice parent aggregation
    let parent: String = { let db = state.db.lock();
        db.query_row("SELECT parent_run_id FROM runs WHERE id=?1", params![run_id], |r| r.get(0)).unwrap_or_default() };
    if !parent.is_empty() {
        let db = state.db.lock();
        let kind: String = db.query_row("SELECT kind FROM runs WHERE id=?1", params![parent], |r| r.get(0)).unwrap_or_default();
        if kind == "slice_parent" {
            let (total, done, failed): (i64,i64,i64) = db.query_row(
                "SELECT COUNT(*), SUM(CASE WHEN status IN ('success','failed','cancelled','unknown') THEN 1 ELSE 0 END), SUM(CASE WHEN status!='success' AND status IN ('failed','cancelled','unknown') THEN 1 ELSE 0 END) FROM runs WHERE parent_run_id=?1",
                params![parent], |r| Ok((r.get(0)?, r.get::<_,Option<i64>>(1)?.unwrap_or(0), r.get::<_,Option<i64>>(2)?.unwrap_or(0)))).unwrap_or((0,0,0));
            if total > 0 && done == total {
                let _ = db.execute("UPDATE runs SET status=?1,finished=?2,summary_json=?3 WHERE id=?4",
                    params![if failed==0 {"success"} else {"failed"}, now(), json!({"slices":total,"failed_slices":failed}).to_string(), parent]);
            }
        }
    }
}
pub fn cancel_requested(state: &AppState, run_id: &str) -> bool {
    let db = state.db.lock();
    db.query_row("SELECT summary_json FROM runs WHERE id=?1", params![run_id], |r| r.get::<_,String>(0)).ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.get("cancel_requested").and_then(|c| c.as_bool())).unwrap_or(false)
}
pub fn fence_valid(state: &AppState, run_id: &str, fencing: i64) -> bool {
    let db = state.db.lock();
    db.query_row("SELECT fencing_gen,lease_expiry FROM runs WHERE id=?1", params![run_id], |r| Ok((r.get::<_,i64>(0)?, r.get::<_,i64>(1)?)))
        .map(|(g, lease)| g == fencing && lease > now()).unwrap_or(false)
}

/// Local executor + workflow engine loop.
pub fn spawn_local_executor(state: AppState) {
    std::thread::spawn(move || loop {
        let claimed = claim_next_local(&state);
        match claimed {
            Some((run, fencing)) => {
                let st = state.clone();
                std::thread::spawn(move || execute_local_run(st, run, fencing));
            }
            None => std::thread::sleep(std::time::Duration::from_millis(500)),
        }
    });
}
fn claim_next_local(state: &AppState) -> Option<(Value, i64)> {
    let max_conc = state.setting("max_concurrent_runs").and_then(|v| v.as_i64()).unwrap_or(10);
    let db = state.db.lock();
    let running: i64 = db.query_row("SELECT COUNT(*) FROM runs WHERE status IN ('running','waiting_approval') AND claimed_by=?1", params![state.instance_id], |r| r.get(0)).unwrap_or(0);
    if running >= max_conc { return None; }
    let mut stmt = db.prepare("SELECT id,project_id,template_id,kind FROM runs WHERE status='queued' ORDER BY priority DESC,created ASC LIMIT 20").ok()?;
    let candidates: Vec<(String,String,Option<String>,String)> = stmt.query_map([], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).ok()?.flatten().collect();
    drop(stmt);
    for (run_id, pid, tid, kind) in candidates {
        if kind == "template" {
            if let Some(tid) = &tid {
                if let Some((_, tdata)) = get_entity(&db, &pid, "template", tid) {
                    let tags = tdata.get("runner_tags").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0);
                    if tags > 0 { continue; } // runner-only
                    // per-template concurrency
                    if let Some(limit) = tdata.get("concurrency").and_then(|v| v.as_i64()) {
                        let cur: i64 = db.query_row("SELECT COUNT(*) FROM runs WHERE template_id=?1 AND status IN ('running','waiting_approval')", params![tid], |r| r.get(0)).unwrap_or(0);
                        if cur >= limit { continue; }
                    }
                }
            }
        }
        let updated = db.execute("UPDATE runs SET status='running',claimed_by=?1,fencing_gen=fencing_gen+1,lease_expiry=?2,started=CASE WHEN started=0 THEN ?3 ELSE started END WHERE id=?4 AND status='queued'",
            params![state.instance_id, now()+180, now(), run_id]).unwrap_or(0);
        if updated == 1 {
            let run = run_json(&db, &run_id)?;
            let fencing = run["fencing_gen"].as_i64().unwrap_or(0);
            return Some((run, fencing));
        }
    }
    None
}
fn execute_local_run(state: AppState, run: Value, fencing: i64) {
    let run_id = run["id"].as_str().unwrap_or("").to_string();
    // heartbeat / lease renewal; on fence loss, cancel flag flips
    let alive = Arc::new(AtomicBool::new(true));
    {
        let st = state.clone(); let rid = run_id.clone(); let alive2 = alive.clone();
        std::thread::spawn(move || {
            while alive2.load(Ordering::SeqCst) {
                std::thread::sleep(std::time::Duration::from_secs(20));
                if !alive2.load(Ordering::SeqCst) { break; }
                let db = st.db.lock();
                let n = db.execute("UPDATE runs SET lease_expiry=?1 WHERE id=?2 AND fencing_gen=?3 AND status IN ('running','waiting_approval')",
                    params![now()+180, rid, fencing]).unwrap_or(0);
                if n == 0 { break; }
            }
        });
    }
    let cancel = || cancel_requested(&state, &run_id) || !fence_valid(&state, &run_id, fencing);
    let fence = || fence_valid(&state, &run_id, fencing);
    if run["kind"].as_str() == Some("workflow") {
        execute_workflow(&state, &run, fencing, &cancel);
        alive.store(false, Ordering::SeqCst);
        return;
    }
    let payload = match build_payload(&state, &run) {
        Ok(p) => p,
        Err(e) => { finish_run(&state, &run_id, fencing, "failed", json!({"error":e}), json!({})); alive.store(false, Ordering::SeqCst); return; }
    };
    log_line(&state, &run_id, "stdout", &format!("[runforge] executing {} on local executor (dev mode) fencing={}", payload["template_name"].as_str().unwrap_or(""), fencing));
    integrations::enqueue_notifications(&state, &run_id, run["project_id"].as_str().unwrap_or(""), "started", &json!({}));
    let workdir = state.project_dir(run["project_id"].as_str().unwrap_or(""));
    let st2 = state.clone(); let rid2 = run_id.clone();
    let mut sink = move |stream: &str, line: &str| log_line(&st2, &rid2, stream, line);
    let approval_wait = |step: &Value, sink: LogSink| -> Result<bool,String> {
        wait_approval(&state, &run, step.get("name").and_then(|v| v.as_str()).unwrap_or("approval"),
                      step.get("timeout_secs").and_then(|v| v.as_i64()).unwrap_or(86400), &cancel, sink)
    };
    let job_ref = |step: &Value, sink: LogSink| -> Result<bool,String> {
        let tid = step.get("template_id").and_then(|v| v.as_str()).ok_or("job_ref needs template_id")?;
        let child = create_run(&state, run["project_id"].as_str().unwrap_or(""), Some(tid), None,
                               step.get("inputs").cloned().unwrap_or(json!({})), "job_ref", &run_id, None)?;
        sink("stdout", &format!("[runforge] job_ref child run {}", child["id"]));
        Ok(wait_run(&state, child["id"].as_str().unwrap_or(""), &cancel) == "success")
    };
    let (status, summary, step_state) = execute_payload(&payload, &workdir, &mut sink, &cancel, &fence, &approval_wait, &job_ref);
    alive.store(false, Ordering::SeqCst);
    finish_run(&state, &run_id, fencing, &status, summary, step_state);
}
pub fn wait_run(state: &AppState, run_id: &str, cancel: &dyn Fn() -> bool) -> String {
    loop {
        let status = { let db = state.db.lock();
            db.query_row("SELECT status FROM runs WHERE id=?1", params![run_id], |r| r.get::<_,String>(0)).unwrap_or_else(|_| "unknown".into()) };
        if ["success","failed","cancelled","unknown"].contains(&status.as_str()) { return status; }
        if cancel() { return "cancelled".into(); }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
}
pub fn wait_approval(state: &AppState, run: &Value, node_id: &str, timeout_secs: i64, cancel: &dyn Fn() -> bool, sink: LogSink) -> Result<bool,String> {
    let run_id = run["id"].as_str().unwrap_or("");
    // reuse existing pending/decided approval for this node (resume-safe)
    let existing: Option<(String,String)> = { let db = state.db.lock();
        db.query_row("SELECT id,status FROM approvals WHERE run_id=?1 AND node_id=?2 ORDER BY created DESC LIMIT 1", params![run_id, node_id],
            |r| Ok((r.get(0)?, r.get(1)?))).ok() };
    let approval_id = match existing {
        Some((aid, status)) if status=="approved" => return Ok(true),
        Some((_, status)) if status=="rejected" => return Ok(false),
        Some((aid, _)) => aid,
        None => {
            let aid = id(); let nonce = token();
            let db = state.db.lock();
            db.execute("INSERT INTO approvals(id,run_id,project_id,node_id,status,nonce_hash,expires,created) VALUES(?1,?2,?3,?4,'pending',?5,?6,?7)",
                params![aid, run_id, run["project_id"].as_str().unwrap_or(""), node_id, sha256hex(nonce.as_bytes()), now()+timeout_secs, now()]).map_err(|e| e.to_string())?;
            let _ = db.execute("UPDATE runs SET status='waiting_approval' WHERE id=?1 AND status='running'", params![run_id]);
            drop(db);
            sink("stdout", &format!("[runforge] waiting for approval (approval {aid})"));
            aid
        }
    };
    let deadline = now() + timeout_secs;
    loop {
        let status: String = { let db = state.db.lock();
            db.query_row("SELECT status FROM approvals WHERE id=?1", params![approval_id], |r| r.get(0)).unwrap_or_else(|_| "expired".into()) };
        match status.as_str() {
            "approved" => { let db = state.db.lock(); let _ = db.execute("UPDATE runs SET status='running' WHERE id=?1", params![run_id]); return Ok(true); }
            "rejected" => return Ok(false),
            _ => {
                if cancel() { return Ok(false); }
                if now() > deadline {
                    let db = state.db.lock();
                    let _ = db.execute("UPDATE approvals SET status='expired' WHERE id=?1 AND status='pending'", params![approval_id]);
                    sink("stderr", "[runforge] approval timed out");
                    return Ok(false);
                }
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
        }
    }
}
fn execute_workflow(state: &AppState, run: &Value, fencing: i64, cancel: &dyn Fn() -> bool) {
    let run_id = run["id"].as_str().unwrap_or("").to_string();
    let pid = run["project_id"].as_str().unwrap_or("").to_string();
    let w = run["inputs"]["_workflow_snapshot"].clone();
    let nodes = w.get("nodes").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let edges = w.get("edges").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let mut step_state = run["step_state"].clone();
    if !step_state.is_object() { step_state = json!({}); }
    let mut done: Map<String,Value> = step_state.get("done").and_then(|v| v.as_object()).cloned().unwrap_or_default();
    log_line(state, &run_id, "stdout", &format!("[runforge] workflow v{} with {} nodes", run["inputs"]["_workflow_version"], nodes.len()));
    loop {
        if cancel() { finish_run(state, &run_id, fencing, "cancelled", json!({"done":done}), json!({"done":done})); return; }
        if !fence_valid(state, &run_id, fencing) { finish_run(state, &run_id, fencing, "unknown", json!({"error":"fence lost"}), json!({"done":done})); return; }
        // find ready node
        let mut progressed = false;
        for node in &nodes {
            let nid = node["id"].as_str().unwrap_or("");
            if done.contains_key(nid) { continue; }
            let incoming: Vec<&Value> = edges.iter().filter(|e| e["to"].as_str()==Some(nid)).collect();
            let ready = if incoming.is_empty() { true } else {
                let convergence = node.get("convergence").and_then(|v| v.as_str()).unwrap_or("all");
                let satisfied = |e: &Value| -> Option<bool> {
                    let from_status = done.get(e["from"].as_str().unwrap_or(""))?.as_str()?;
                    let on = e.get("on").and_then(|v| v.as_str()).unwrap_or("success");
                    Some(match on { "success" => from_status=="success", "failure" => from_status!="success", "always" => true, _ => false })
                };
                if convergence == "any" { incoming.iter().any(|e| satisfied(e)==Some(true)) }
                else { incoming.iter().all(|e| satisfied(e)==Some(true)) }
            };
            // node whose incoming all decided but none satisfied -> skipped
            let all_decided = !incoming.is_empty() && incoming.iter().all(|e| done.contains_key(e["from"].as_str().unwrap_or("")));
            if !ready && all_decided {
                done.insert(nid.to_string(), json!("skipped")); progressed = true;
                log_line(state, &run_id, "stdout", &format!("[runforge] node {nid} skipped (branch not taken)"));
                continue;
            }
            if !ready { continue; }
            progressed = true;
            let ntype = node.get("type").and_then(|v| v.as_str()).unwrap_or("template");
            log_line(state, &run_id, "stdout", &format!("[runforge] workflow node {nid} ({ntype})"));
            let result = match ntype {
                "approval" => {
                    let mut sink = |s:&str,l:&str| log_line(state, &run_id, s, l);
                    match wait_approval(state, run, nid, node.get("timeout_secs").and_then(|v| v.as_i64()).unwrap_or(86400), cancel, &mut sink) {
                        Ok(true) => "success", _ => "failed",
                    }
                }
                "delay" => { let secs = node.get("seconds").and_then(|v| v.as_u64()).unwrap_or(1);
                    for _ in 0..secs { if cancel() { break; } std::thread::sleep(std::time::Duration::from_secs(1)); } "success" }
                _ => {
                    let tid = node.get("template_id").and_then(|v| v.as_str()).unwrap_or("");
                    match create_run(state, &pid, Some(tid), None, node.get("inputs").cloned().unwrap_or(json!({})), "workflow", &run_id, None) {
                        Ok(child) => { let cid = child["id"].as_str().unwrap_or("").to_string();
                            log_line(state, &run_id, "stdout", &format!("[runforge] node {nid} child run {cid}"));
                            // parent holds no concurrency slot while child runs: lease kept, status waiting
                            let st = wait_run(state, &cid, cancel);
                            if st=="success" {"success"} else {"failed"} }
                        Err(e) => { log_line(state, &run_id, "stderr", &format!("node {nid} launch failed: {e}")); "failed" }
                    }
                }
            };
            done.insert(nid.to_string(), json!(result));
            // persist checkpoint
            { let db = state.db.lock();
              let _ = db.execute("UPDATE runs SET step_state_json=?1 WHERE id=?2 AND fencing_gen=?3", params![json!({"done":done}).to_string(), run_id, fencing]); }
            break; // re-evaluate readiness
        }
        if done.len() >= nodes.len() {
            let failed = done.values().any(|v| v.as_str()==Some("failed"));
            finish_run(state, &run_id, fencing, if failed {"failed"} else {"success"}, json!({"done":done}), json!({"done":done}));
            return;
        }
        if !progressed {
            // waiting on something external (approval decided by another path) or deadlock
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    }
}

/// Scheduler: leader lease (same-host takeover), schedules, blackout, missed fires,
/// orphan reconciliation, secret sync, health checks, retention, notifications.
pub fn spawn_scheduler(state: AppState) {
    std::thread::spawn(move || {
        let mut last_tick = now();
        let mut last_retention = 0i64;
        loop {
            std::thread::sleep(std::time::Duration::from_secs(5));
            if !acquire_leader(&state) { last_tick = now(); continue; }
            let tick = now();
            scheduler_tick(&state, last_tick, tick);
            if tick - last_retention > 3600 { retention(&state); last_retention = tick; }
            integrations::process_outbox(&state);
            last_tick = tick;
        }
    });
}
fn acquire_leader(state: &AppState) -> bool {
    let db = state.db.lock();
    let _ = db.execute("INSERT OR IGNORE INTO leader_lease(id,holder,expires) VALUES(1,'',0)", []);
    db.execute("UPDATE leader_lease SET holder=?1,expires=?2 WHERE id=1 AND (holder=?1 OR expires<?3)",
        params![state.instance_id, now()+15, now()]).map(|n| n==1).unwrap_or(false)
}
pub fn scheduler_tick(state: &AppState, last_tick: i64, tick: i64) {
    // orphan reconciliation: expired lease + still running -> UNKNOWN (never blind replay)
    {
        let db = state.db.lock();
        let mut stmt = match db.prepare("SELECT id FROM runs WHERE status='running' AND lease_expiry>0 AND lease_expiry<?1") { Ok(s)=>s, Err(_)=>return };
        let orphans: Vec<String> = stmt.query_map(params![tick], |r| r.get(0)).map(|rows| rows.flatten().collect()).unwrap_or_default();
        drop(stmt);
        for rid in orphans {
            let _ = db.execute("UPDATE runs SET status='unknown',finished=?1,summary_json=?2 WHERE id=?3 AND status='running'",
                params![tick, json!({"error":"executor lease expired; side effect may have occurred (UNKNOWN, not replayed)"}).to_string(), rid]);
            drop(db);
            state.audit("scheduler", "run.orphan_unknown", &format!("run:{rid}"), &json!({}));
            return scheduler_tick(state, last_tick, tick);
        }
    }
    // approval expiry
    { let db = state.db.lock();
      let _ = db.execute("UPDATE approvals SET status='expired' WHERE status='pending' AND expires<?1", params![tick]); }
    // schedules
    let schedules: Vec<(String,String,String,Value)> = {
        let db = state.db.lock();
        let mut stmt = match db.prepare("SELECT id,project_id,name,data_json FROM entities WHERE kind='schedule'") { Ok(s)=>s, Err(_)=>return };
        stmt.query_map([], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?)))
            .map(|rows| rows.flatten().map(|(a,b,c,d)| (a,b,c,serde_json::from_str(&d).unwrap_or(json!({})))).collect()).unwrap_or_default()
    };
    for (sid, pid, _name, data) in schedules {
        if !data.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true) { continue; }
        let cron = data.get("cron").and_then(|v| v.as_str()).unwrap_or("");
        if !cron_valid(cron) { continue; }
        let tz = data.get("tz_offset_min").and_then(|v| v.as_i64()).unwrap_or(0);
        let last_fired = data.get("last_fired").and_then(|v| v.as_i64()).unwrap_or(0);
        // check each minute boundary since last tick
        let mut minute = (last_tick / 60 + 1) * 60;
        while minute <= tick {
            if cron_matches(cron, minute, tz) && last_fired < minute {
                if in_blackout(state, &pid, minute) {
                    record_missed(state, &sid, &pid, minute, "blackout window");
                } else if tick - minute > 120 && !data.get("catch_up").and_then(|v| v.as_bool()).unwrap_or(false) {
                    record_missed(state, &sid, &pid, minute, "missed fire (scheduler down), catch_up off");
                } else {
                    fire_schedule(state, &sid, &pid, &data);
                }
                mark_schedule_fired(state, &sid, minute);
            }
            minute += 60;
        }
    }
    // secret sync + node health (every tick is fine; they self-throttle by last_* fields)
    integrations::secret_sync_tick(state);
    health_tick(state);
}
fn in_blackout(state: &AppState, pid: &str, at: i64) -> bool {
    let db = state.db.lock();
    let mut stmt = match db.prepare("SELECT data_json FROM entities WHERE project_id=?1 AND kind='blackout'") { Ok(s)=>s, Err(_)=>return false };
    let rows: Vec<String> = stmt.query_map(params![pid], |r| r.get(0)).map(|r| r.flatten().collect()).unwrap_or_default();
    for row in rows {
        let d: Value = serde_json::from_str(&row).unwrap_or(json!({}));
        let start = d.get("start").and_then(|v| v.as_i64()).unwrap_or(0);
        let end = d.get("end").and_then(|v| v.as_i64()).unwrap_or(0);
        if start <= at && at <= end { return true; }
        if let Some(cron) = d.get("cron").and_then(|v| v.as_str()) { if cron_matches(cron, at, 0) { return true; } }
    }
    false
}
fn record_missed(state: &AppState, sid: &str, pid: &str, ts: i64, reason: &str) {
    let db = state.db.lock();
    let _ = db.execute("INSERT INTO missed_fires(id,schedule_id,project_id,ts,reason) VALUES(?1,?2,?3,?4,?5)", params![id(), sid, pid, ts, reason]);
}
fn mark_schedule_fired(state: &AppState, sid: &str, minute: i64) {
    let db = state.db.lock();
    if let Ok(data_str) = db.query_row("SELECT data_json FROM entities WHERE id=?1", params![sid], |r| r.get::<_,String>(0)) {
        let mut d: Value = serde_json::from_str(&data_str).unwrap_or(json!({}));
        d["last_fired"] = json!(minute);
        let _ = db.execute("UPDATE entities SET data_json=?1,updated=?2 WHERE id=?3", params![d.to_string(), now(), sid]);
    }
}
pub fn fire_schedule(state: &AppState, sid: &str, pid: &str, data: &Value) -> Result<Value,String> {
    if let Some(tid) = data.get("template_id").and_then(|v| v.as_str()) {
        create_run(state, pid, Some(tid), None, data.get("inputs").cloned().unwrap_or(json!({})), &format!("schedule:{sid}"), "", None)
    } else if let Some(wid) = data.get("workflow_id").and_then(|v| v.as_str()) {
        create_run(state, pid, None, Some(wid), data.get("inputs").cloned().unwrap_or(json!({})), &format!("schedule:{sid}"), "", None)
    } else { Err("schedule has no template_id/workflow_id".into()) }
}
fn health_tick(state: &AppState) {
    let hosts: Vec<(String,String,Value)> = {
        let db = state.db.lock();
        let mut stmt = match db.prepare("SELECT id,project_id,data_json FROM entities WHERE kind='host'") { Ok(s)=>s, Err(_)=>return };
        stmt.query_map([], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?)))
            .map(|rows| rows.flatten().map(|(a,b,c)| (a,b,serde_json::from_str(&c).unwrap_or(json!({})))).collect()).unwrap_or_default()
    };
    for (hid, _pid, data) in hosts {
        let interval = data.get("health_interval_secs").and_then(|v| v.as_i64()).unwrap_or(0);
        if interval <= 0 { continue; }
        let last = data.get("health_checked_at").and_then(|v| v.as_i64()).unwrap_or(0);
        if now() - last < interval { continue; }
        let st = state.clone();
        std::thread::spawn(move || { let _ = check_host_health(&st, &hid); });
    }
}
pub fn check_host_health(state: &AppState, host_id: &str) -> Result<Value,String> {
    let (pid, data) = { let db = state.db.lock();
        db.query_row("SELECT project_id,data_json FROM entities WHERE id=?1 AND kind='host'", params![host_id],
            |r| Ok((r.get::<_,String>(0)?, r.get::<_,String>(1)?))).map_err(|_| "host not found".to_string())? };
    let mut data: Value = serde_json::from_str(&data).unwrap_or(json!({}));
    let addr = data.get("address").and_then(|v| v.as_str()).unwrap_or("127.0.0.1").to_string();
    let port = data.get("health_port").and_then(|v| v.as_u64()).unwrap_or(22) as u16;
    let healthy = format!("{addr}:{port}").parse::<std::net::SocketAddr>()
        .map(|sa| std::net::TcpStream::connect_timeout(&sa, std::time::Duration::from_secs(3)).is_ok())
        .unwrap_or_else(|_| {
            use std::net::ToSocketAddrs;
            (addr.as_str(), port).to_socket_addrs().map(|mut a| a.next()
                .map(|sa| std::net::TcpStream::connect_timeout(&sa, std::time::Duration::from_secs(3)).is_ok()).unwrap_or(false)).unwrap_or(false)
        });
    data["health"] = json!(if healthy {"healthy"} else {"unhealthy"});
    data["health_checked_at"] = json!(now());
    { let db = state.db.lock();
      let _ = db.execute("UPDATE entities SET data_json=?1,updated=?2 WHERE id=?3", params![data.to_string(), now(), host_id]); }
    let _ = pid;
    Ok(json!({"host_id":host_id,"healthy":healthy,"checked_at":now()}))
}
fn retention(state: &AppState) {
    let days = state.setting("retention_days").and_then(|v| v.as_i64()).unwrap_or(90);
    if days <= 0 { return; }
    let cutoff = now() - days*86400;
    let retention_audit = state.setting_bool("retention_audit", false);
    let db = state.db.lock();
    let _ = db.execute("DELETE FROM run_logs WHERE run_id IN (SELECT id FROM runs WHERE finished>0 AND finished<?1)", params![cutoff]);
    let _ = db.execute("DELETE FROM sessions WHERE expires<?1", params![now()]);
    let _ = db.execute("DELETE FROM webhook_debug WHERE ts<?1", params![cutoff]);
    if retention_audit { let _ = db.execute("DELETE FROM audit WHERE ts<?1", params![cutoff]); }
}
