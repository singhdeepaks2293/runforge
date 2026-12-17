//! Runner agent: poll-claim-execute with fencing, log streaming, relay hop.
use crate::exec::*;
use crate::util::*;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub struct RunnerConfig {
    pub server: String, pub token: String, pub tags: Vec<String>,
    pub name: String, pub relay_listen: Option<u16>,
}
fn api(server: &str, method: &str, path: &str, credential: &str, body: Option<&Value>) -> Result<(u16, Value), String> {
    let agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(30))).build().new_agent();
    let url = format!("{}{}", server.trim_end_matches('/'), path);
    let mut resp = if method == "POST" {
        let mut req = agent.post(&url);
        if !credential.is_empty() { req = req.header("Authorization", &format!("Bearer {credential}")); }
        match body { Some(b) => req.header("Content-Type","application/json").send(b.to_string()), None => req.send("") }
    } else {
        let mut req = agent.get(&url);
        if !credential.is_empty() { req = req.header("Authorization", &format!("Bearer {credential}")); }
        req.call()
    }.map_err(|e| e.to_string())?;
    let status = resp.status().as_u16();
    let text = resp.body_mut().read_to_string().unwrap_or_default();
    Ok((status, serde_json::from_str(&text).unwrap_or(json!({"raw":text}))))
}
pub fn run_runner(cfg: RunnerConfig) -> Result<(), String> {
    // Enroll (token = enrollment token) or use token as existing credential.
    let credential = match api(&cfg.server, "POST", "/api/runner/register", "",
        Some(&json!({"enrollment_token":cfg.token,"name":cfg.name,"tags":cfg.tags}))) {
        Ok((200, v)) => { println!("[runner] registered as {} project {}", v["runner_id"], v["project_id"]);
                           v["credential"].as_str().unwrap_or("").to_string() }
        _ => { println!("[runner] using token as existing credential"); cfg.token.clone() }
    };
    if let Some(port) = cfg.relay_listen {
        let server = cfg.server.clone();
        std::thread::spawn(move || relay_server(port, server));
        println!("[runner] relay listening on :{port} -> {}", cfg.server);
    }
    // heartbeat
    {
        let server = cfg.server.clone(); let cred = credential.clone();
        std::thread::spawn(move || loop {
            let _ = api(&server, "POST", "/api/runner/heartbeat", &cred, Some(&json!({})));
            std::thread::sleep(std::time::Duration::from_secs(15));
        });
    }
    println!("[runner] {} polling {} tags={:?}", cfg.name, cfg.server, cfg.tags);
    loop {
        match api(&cfg.server, "POST", "/api/runner/claim", &credential, Some(&json!({"tags":cfg.tags,"name":cfg.name}))) {
            Ok((200, v)) if !v["run"].is_null() => {
                execute_claimed(&cfg, &credential, &v);
            }
            Ok((200, _)) => std::thread::sleep(std::time::Duration::from_secs(2)),
            Ok((status, v)) => { eprintln!("[runner] claim HTTP {status}: {v}"); std::thread::sleep(std::time::Duration::from_secs(5)); }
            Err(e) => { eprintln!("[runner] claim error: {e}"); std::thread::sleep(std::time::Duration::from_secs(5)); }
        }
    }
}
fn execute_claimed(cfg: &RunnerConfig, credential: &str, claim: &Value) {
    let run = &claim["run"];
    let run_id = run["id"].as_str().unwrap_or("").to_string();
    let fencing = claim["fencing_gen"].as_i64().unwrap_or(0);
    let payload = claim["payload"].clone();
    println!("[runner] executing run {run_id} fencing={fencing}");
    let workdir = std::env::temp_dir().join(format!("runforge-runner-{}-{}", cfg.name, run_id));
    std::fs::create_dir_all(&workdir).ok();
    let lines: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
    let seq = Arc::new(Mutex::new(0i64));
    let server = cfg.server.clone(); let cred = credential.to_string(); let rid = run_id.clone();
    let lines2 = lines.clone();
    let flush = move |lines: &Arc<Mutex<Vec<Value>>>| {
        let batch: Vec<Value> = { let mut l = lines.lock().unwrap(); std::mem::take(&mut *l) };
        if !batch.is_empty() {
            let _ = api(&server, "POST", "/api/runner/logs", &cred,
                        Some(&json!({"run_id":rid,"fencing_gen":fencing,"lines":batch})));
        }
    };
    let flush = Arc::new(flush);
    let mut sink = {
        let lines = lines.clone(); let seq = seq.clone(); let flush = flush.clone();
        move |stream: &str, line: &str| {
            println!("[{stream}] {line}");
            let n = { let mut s = seq.lock().unwrap(); *s += 1; *s };
            let should_flush = { let mut l = lines.lock().unwrap();
                l.push(json!({"seq":n,"stream":stream,"line":line})); l.len() >= 20 };
            if should_flush { flush(&lines); }
        }
    };
    let cancelled = Arc::new(AtomicBool::new(false));
    let fence_ok = Arc::new(AtomicBool::new(true));
    {
        let server = cfg.server.clone(); let cred = credential.to_string(); let rid = run_id.clone();
        let cancelled = cancelled.clone(); let fence_ok = fence_ok.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(2));
            if let Ok((200, v)) = api(&server, "GET", &format!("/api/runner/cancel-check?run_id={rid}&fencing_gen={fencing}"), &cred, None) {
                if v["cancel_requested"].as_bool().unwrap_or(false) { cancelled.store(true, Ordering::SeqCst); }
                if !v["fence_valid"].as_bool().unwrap_or(true) { fence_ok.store(false, Ordering::SeqCst); cancelled.store(true, Ordering::SeqCst); }
            }
        });
    }
    let cancel = || cancelled.load(Ordering::SeqCst);
    let fence = || fence_ok.load(Ordering::SeqCst);
    let approval_wait = |_step: &Value, sink: LogSink| -> Result<bool,String> {
        sink("stderr", "approval steps run on server executor; use workflow approval nodes with runners");
        Err("approval step not supported on runner".into())
    };
    let job_ref = |_step: &Value, sink: LogSink| -> Result<bool,String> {
        sink("stderr", "job_ref steps run on server executor");
        Err("job_ref step not supported on runner".into())
    };
    let (status, summary, step_state) = execute_payload(&payload, &workdir, &mut sink, &cancel, &fence, &approval_wait, &job_ref);
    flush(&lines2);
    match api(&cfg.server, "POST", "/api/runner/complete", credential,
              Some(&json!({"run_id":run_id,"fencing_gen":fencing,"status":status,"summary":summary,"step_state":step_state}))) {
        Ok((200,_)) => println!("[runner] run {run_id} {status}"),
        Ok((s,v)) => eprintln!("[runner] complete HTTP {s}: {v}"),
        Err(e) => eprintln!("[runner] complete error: {e}"),
    }
    let _ = std::fs::remove_dir_all(&workdir);
}
/// Relay hop: child runner polls this parent, which forwards HTTP to the server
/// with the child's own credential (headers preserved). Lightweight mesh, not receptor.
fn relay_server(port: u16, server: String) {
    let listener = match std::net::TcpListener::bind(("0.0.0.0", port)) {
        Ok(l) => l, Err(e) => { eprintln!("[relay] bind failed: {e}"); return; }
    };
    for stream in listener.incoming() {
        if let Ok(mut stream) = stream {
            let server = server.clone();
            std::thread::spawn(move || {
                let mut buf = Vec::new(); let mut tmp = [0u8;8192];
                // read headers
                loop {
                    match stream.read(&mut tmp) {
                        Ok(0) => break,
                        Ok(n) => { buf.extend(&tmp[..n]); if buf.windows(4).any(|w| w==b"\r\n\r\n") { break; } }
                        Err(_) => return,
                    }
                }
                let text = String::from_utf8_lossy(&buf).to_string();
                let mut parts = text.splitn(2, "\r\n\r\n");
                let head = parts.next().unwrap_or("").to_string();
                let mut body = parts.next().unwrap_or("").as_bytes().to_vec();
                let content_length: usize = head.lines().find_map(|l| {
                    let (k,v) = l.split_once(':')?;
                    if k.eq_ignore_ascii_case("content-length") { v.trim().parse().ok() } else { None }
                }).unwrap_or(0);
                while body.len() < content_length {
                    match stream.read(&mut tmp) { Ok(0)=>break, Ok(n)=>body.extend(&tmp[..n]), Err(_)=>break }
                }
                let first = head.lines().next().unwrap_or("");
                let mut it = first.split_whitespace();
                let method = it.next().unwrap_or("GET").to_string();
                let path = it.next().unwrap_or("/").to_string();
                let auth = head.lines().find_map(|l| {
                    let (k,v) = l.split_once(':')?;
                    if k.eq_ignore_ascii_case("authorization") { Some(v.trim().to_string()) } else { None }
                }).unwrap_or_default();
                let credential = auth.strip_prefix("Bearer ").unwrap_or("").to_string();
                let body_json: Option<Value> = if body.is_empty() { None } else { serde_json::from_slice(&body).ok() };
                let (status, value) = api(&server, &method, &path, &credential, body_json.as_ref())
                    .unwrap_or((502, json!({"error":"relay upstream failed"})));
                let resp_body = value.to_string();
                let resp = format!("HTTP/1.1 {} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    status, resp_body.len(), resp_body);
                let _ = stream.write_all(resp.as_bytes());
            });
        }
    }
}
