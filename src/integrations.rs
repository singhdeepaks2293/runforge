//! External secret stores, notifications, integrations, S3 log offload.
//! Vendor calls are real HTTP implementations, labelled untested-vs-real-vendor.
use crate::db::*;
use crate::exec::LogSink;
use crate::util::*;
use rusqlite::params;
use serde_json::{json, Value};
use std::io::{Read, Write};

fn field(data: &Value, key: &str, state: &AppState) -> String {
    data.get(key).and_then(|v| v.as_str()).map(|s| {
        if is_encrypted(s) { decrypt(&state.master_key, s).unwrap_or_default() } else { s.to_string() }
    }).unwrap_or_default()
}
/// Fetch a secret from an external source entity. Returns plaintext (caller encrypts/redacts).
pub fn fetch_secret(state: &AppState, source: &Value, path: &str) -> Result<String,String> {
    let stype = source.get("type").and_then(|v| v.as_str()).unwrap_or("generic");
    let allow_private = state.setting_bool("allow_private_urls", false);
    match stype {
        "env" => std::env::var(path).map_err(|_| format!("env var {path} not set")),
        "file" => std::fs::read_to_string(path).map(|s| s.trim().to_string()).map_err(|e| e.to_string()),
        "vault" | "openbao" => {
            let addr = field(source, "address", state);
            let mut token = field(source, "token", state);
            if token.is_empty() { // AppRole
                let role_id = field(source, "role_id", state);
                let secret_id = field(source, "secret_id", state);
                let (status, body) = http_send("POST", &format!("{addr}/v1/auth/approle/login"), &[("Content-Type".into(),"application/json".into())],
                    Some(&json!({"role_id":role_id,"secret_id":secret_id}).to_string()), allow_private)?;
                if status != 200 { return Err(format!("Vault AppRole login HTTP {status}")); }
                token = serde_json::from_str::<Value>(&body).ok()
                    .and_then(|v| v["auth"]["client_token"].as_str().map(|s| s.to_string())).ok_or("no client_token")?;
            }
            let mount = source.get("mount").and_then(|v| v.as_str()).unwrap_or("secret");
            let (status, body) = http_get(&format!("{addr}/v1/{mount}/data/{path}"), &[("X-Vault-Token".into(), token)], allow_private)?;
            if status != 200 { return Err(format!("Vault read HTTP {status}")); }
            let v: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
            let data = &v["data"]["data"];
            if let Some(s) = data.as_str() { return Ok(s.to_string()); }
            Ok(data.to_string())
        }
        "aws" => {
            let region = source.get("region").and_then(|v| v.as_str()).unwrap_or("us-east-1");
            let url = format!("https://secretsmanager.{region}.amazonaws.com/");
            let payload = json!({"SecretId": path}).to_string();
            let headers = sigv4_headers(&field(source,"access_key",state), &field(source,"secret_key",state), region, "secretsmanager", "POST", &url, &payload,
                &[("content-type".into(),"application/x-amz-json-1.1".into()),("x-amz-target".into(),"secretsmanager.GetSecretValue".into())]);
            let (status, body) = http_send("POST", &url, &headers, Some(&payload), false)?;
            if status != 200 { return Err(format!("AWS Secrets Manager HTTP {status}")); }
            let v: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
            Ok(v["SecretString"].as_str().unwrap_or("").to_string())
        }
        "azure" => {
            let tenant = field(source, "tenant_id", state);
            let token_url = format!("https://login.microsoftonline.com/{tenant}/oauth2/v2.0/token");
            let form = format!("grant_type=client_credentials&client_id={}&client_secret={}&scope=https://vault.azure.net/.default",
                urlencode(&field(source,"client_id",state)), urlencode(&field(source,"client_secret",state)));
            let (status, body) = http_send("POST", &token_url, &[("Content-Type".into(),"application/x-www-form-urlencoded".into())], Some(&form), false)?;
            if status != 200 { return Err(format!("Azure token HTTP {status}")); }
            let token = serde_json::from_str::<Value>(&body).ok().and_then(|v| v["access_token"].as_str().map(|s| s.to_string())).ok_or("no access_token")?;
            let vault = field(source, "vault_url", state);
            let (status, body) = http_get(&format!("{vault}/secrets/{path}?api-version=7.4"), &[("Authorization".into(), format!("Bearer {token}"))], allow_private)?;
            if status != 200 { return Err(format!("Azure Key Vault HTTP {status}")); }
            let v: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
            Ok(v["value"].as_str().unwrap_or("").to_string())
        }
        "gcp" => {
            let project = field(source, "project", state);
            let token = field(source, "access_token", state);
            let url = format!("https://secretmanager.googleapis.com/v1/projects/{project}/secrets/{path}/versions/latest:access");
            let (status, body) = http_get(&url, &[("Authorization".into(), format!("Bearer {token}"))], false)?;
            if status != 200 { return Err(format!("GCP Secret Manager HTTP {status}")); }
            let v: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
            use base64::Engine;
            let raw = base64::engine::general_purpose::STANDARD.decode(v["payload"]["data"].as_str().unwrap_or("")).map_err(|e| e.to_string())?;
            Ok(String::from_utf8_lossy(&raw).to_string())
        }
        _ => { // generic REST: Conjur / Delinea / Devolutions / custom
            let base = field(source, "base_url", state);
            let url = if path.starts_with("http") { path.to_string() } else { format!("{base}/{path}") };
            let mut headers = Vec::new();
            let api_key = field(source, "api_key", state);
            if !api_key.is_empty() { headers.push(("Authorization".into(), format!("Bearer {api_key}"))); }
            if let Some(h) = source.get("headers").and_then(|v| v.as_object()) {
                for (k,v) in h { headers.push((k.clone(), v.as_str().unwrap_or("").to_string())); }
            }
            let (status, body) = http_get(&url, &headers, allow_private)?;
            if status != 200 { return Err(format!("generic secret source HTTP {status}")); }
            if let Ok(v) = serde_json::from_str::<Value>(&body) {
                if let Some(s) = v.get("value").and_then(|x| x.as_str()) { return Ok(s.to_string()); }
                if let Some(s) = v.get("secret").and_then(|x| x.as_str()) { return Ok(s.to_string()); }
            }
            Ok(body.trim().to_string())
        }
    }
}
pub fn urlencode(s: &str) -> String {
    s.bytes().map(|b| match b { b'A'..=b'Z'|b'a'..=b'z'|b'0'..=b'9'|b'-'|b'_'|b'.'|b'~' => (b as char).to_string(), _ => format!("%{:02X}", b) }).collect()
}
/// Scheduled secret sync: pull configured paths into keystore (encrypted, audited).
pub fn secret_sync_tick(state: &AppState) {
    let sources: Vec<(String,String,String,Value)> = {
        let db = state.db.lock();
        let mut stmt = match db.prepare("SELECT id,project_id,name,data_json FROM entities WHERE kind='secret_source'") { Ok(s)=>s, Err(_)=>return };
        stmt.query_map([], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?)))
            .map(|rows| rows.flatten().map(|(a,b,c,d)| (a,b,c,serde_json::from_str(&d).unwrap_or(json!({})))).collect()).unwrap_or_default()
    };
    for (sid, pid, _name, data) in sources {
        let interval = data.get("sync_interval_secs").and_then(|v| v.as_i64()).unwrap_or(0);
        if interval <= 0 { continue; }
        let last = data.get("last_sync").and_then(|v| v.as_i64()).unwrap_or(0);
        if now() - last < interval { continue; }
        let st = state.clone();
        std::thread::spawn(move || { let _ = sync_secret_source(&st, &pid, &sid); });
    }
}
pub fn sync_secret_source(state: &AppState, pid: &str, sid: &str) -> Result<Value,String> {
    let (name, data) = { let db = state.db.lock();
        get_entity(&db, pid, "secret_source", sid).ok_or("secret source not found")? };
    let mappings = data.get("sync").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let mut synced = Vec::new();
    for m in &mappings {
        let path = m.get("path").and_then(|v| v.as_str()).unwrap_or("");
        let key_name = m.get("key_name").and_then(|v| v.as_str()).unwrap_or(path);
        let value = fetch_secret(state, &data, path)?;
        let db = state.db.lock();
        let existing = find_entity_by_name(&db, pid, "key", key_name);
        let key_data = json!({"type":"password","secret": encrypt(&state.master_key, &value), "synced_from": name, "synced_at": now()});
        match existing {
            Some((kid,_,_)) => { let _ = db.execute("UPDATE entities SET data_json=?1,updated=?2 WHERE id=?3", params![key_data.to_string(), now(), kid]); }
            None => { let _ = db.execute("INSERT INTO entities(id,project_id,kind,name,data_json,created,updated) VALUES(?1,?2,'key',?3,?4,?5,?5)",
                params![id(), pid, key_name, key_data.to_string(), now()]); }
        }
        synced.push(key_name.to_string());
    }
    { let db = state.db.lock();
      let mut d = data.clone(); d["last_sync"] = json!(now());
      let _ = db.execute("UPDATE entities SET data_json=?1 WHERE id=?2", params![d.to_string(), sid]); }
    state.audit("secret-sync", "secret.sync", &format!("secret_source:{sid}"), &json!({"keys":synced}));
    Ok(json!({"synced":synced}))
}

// ---------- Notifications ----------
pub fn enqueue_notifications(state: &AppState, run_id: &str, pid: &str, event: &str, summary: &Value) {
    let channels: Vec<(String,Value)> = {
        let db = state.db.lock();
        let mut stmt = match db.prepare("SELECT name,data_json FROM entities WHERE project_id=?1 AND kind='notification'") { Ok(s)=>s, Err(_)=>return };
        stmt.query_map(params![pid], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?)))
            .map(|rows| rows.flatten().map(|(n,d)| (n, serde_json::from_str(&d).unwrap_or(json!({})))).collect()).unwrap_or_default()
    };
    for (name, data) in channels {
        let triggers: Vec<String> = data.get("triggers").and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
            .unwrap_or_else(|| vec!["success".into(),"failed".into()]);
        let mut fire = triggers.iter().any(|t| t == event || (t=="failure" && event=="failed") || (t=="start" && event=="started"));
        if triggers.iter().any(|t| t=="avg_duration") && (event=="success" || event=="failed") {
            // fire if this run duration > 2x template average
            let db = state.db.lock();
            let (started, finished, tid): (i64,i64,Option<String>) = db.query_row("SELECT started,finished,template_id FROM runs WHERE id=?1", params![run_id],
                |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?))).unwrap_or((0,0,None));
            if let Some(tid) = tid {
                let avg: Option<f64> = db.query_row("SELECT AVG(finished-started) FROM runs WHERE template_id=?1 AND finished>started AND id!=?2",
                    params![tid, run_id], |r| r.get(0)).ok().flatten();
                if let Some(avg) = avg { if avg > 0.0 && (finished-started) as f64 > 2.0*avg { fire = true; } }
            }
        }
        if triggers.iter().any(|t| t=="retryable") && event=="failed" { fire = true; }
        if !fire { continue; }
        let payload = json!({"channel":name,"config":data,"event":event,"run_id":run_id,"project_id":pid,"summary":summary});
        let db = state.db.lock();
        let _ = db.execute("INSERT INTO notifications_outbox(id,run_id,channel,payload,status,attempts,next_try,created) VALUES(?1,?2,?3,?4,'pending',0,?5,?5)",
            params![id(), run_id, name, payload.to_string(), now()]);
    }
}
pub fn process_outbox(state: &AppState) {
    let items: Vec<(String,String,i64)> = {
        let db = state.db.lock();
        let mut stmt = match db.prepare("SELECT id,payload,attempts FROM notifications_outbox WHERE status='pending' AND next_try<=?1 LIMIT 20") { Ok(s)=>s, Err(_)=>return };
        stmt.query_map(params![now()], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)?)))
            .map(|rows| rows.flatten().collect()).unwrap_or_default()
    };
    for (oid, payload_str, attempts) in items {
        let payload: Value = serde_json::from_str(&payload_str).unwrap_or(json!({}));
        let result = send_notification(state, &payload);
        let db = state.db.lock();
        match result {
            Ok(_) => { let _ = db.execute("UPDATE notifications_outbox SET status='sent' WHERE id=?1", params![oid]); }
            Err(_) if attempts >= 5 => { let _ = db.execute("UPDATE notifications_outbox SET status='dead',attempts=?1 WHERE id=?2", params![attempts+1, oid]); }
            Err(_) => { let backoff = 30 * (1 << attempts.min(5));
                         let _ = db.execute("UPDATE notifications_outbox SET attempts=?1,next_try=?2 WHERE id=?3", params![attempts+1, now()+backoff, oid]); }
        }
    }
}
pub fn send_notification(state: &AppState, payload: &Value) -> Result<(),String> {
    let config = &payload["config"];
    let channel = config.get("type").and_then(|v| v.as_str()).unwrap_or("webhook");
    let text = format!("RunForge run {} {} (project {})", payload["run_id"].as_str().unwrap_or(""), payload["event"].as_str().unwrap_or(""), payload["project_id"].as_str().unwrap_or(""));
    let allow_private = state.setting_bool("allow_private_urls", false);
    let url = field(config, "url", state);
    let body = match channel {
        "slack" | "rocketchat" => json!({"text": text}),
        "discord" => json!({"content": text}),
        "teams" => json!({"@type":"MessageCard","@context":"https://schema.org/extensions","summary":"RunForge","text":text}),
        "telegram" => json!({"chat_id": config.get("chat_id").cloned().unwrap_or(json!("")), "text": text}),
        "gotify" => json!({"title":"RunForge","message":text,"priority":5}),
        "dingtalk" => json!({"msgtype":"text","text":{"content":text}}),
        "email" => return send_email(state, config, &text),
        _ => json!({"event":payload["event"],"run_id":payload["run_id"],"project_id":payload["project_id"],"summary":payload["summary"],"text":text}),
    };
    let mut headers = vec![("Content-Type".into(), "application/json".into())];
    let token = field(config, "token", state);
    if !token.is_empty() { headers.push(("Authorization".into(), format!("Bearer {token}"))); }
    let (status, _) = http_send("POST", &url, &headers, Some(&body.to_string()), allow_private)?;
    if (200..300).contains(&status) { Ok(()) } else { Err(format!("notification HTTP {status}")) }
}
fn send_email(state: &AppState, config: &Value, text: &str) -> Result<(),String> {
    // Plain SMTP (no TLS) — labelled; use a local relay / submission proxy for TLS.
    let host = field(config, "smtp_host", state);
    let port = config.get("smtp_port").and_then(|v| v.as_u64()).unwrap_or(25) as u16;
    let from = field(config, "from", state);
    let to = field(config, "to", state);
    let mut stream = std::net::TcpStream::connect((host.as_str(), port)).map_err(|e| e.to_string())?;
    stream.set_read_timeout(Some(std::time::Duration::from_secs(10))).ok();
    let mut read_line = |stream: &mut std::net::TcpStream| -> String {
        let mut buf = [0u8;1024]; let n = stream.read(&mut buf).unwrap_or(0);
        String::from_utf8_lossy(&buf[..n]).to_string()
    };
    let _ = read_line(&mut stream);
    for cmd in [format!("HELO runforge\r\n"), format!("MAIL FROM:<{from}>\r\n"), format!("RCPT TO:<{to}>\r\n"), "DATA\r\n".into()] {
        stream.write_all(cmd.as_bytes()).map_err(|e| e.to_string())?;
        let resp = read_line(&mut stream);
        if resp.starts_with('5') { return Err(format!("SMTP: {resp}")); }
    }
    stream.write_all(format!("From: {from}\r\nTo: {to}\r\nSubject: RunForge notification\r\n\r\n{text}\r\n.\r\nQUIT\r\n").as_bytes()).map_err(|e| e.to_string())?;
    Ok(())
}

// ---------- Integration step actions ----------
pub fn run_integration(step: &Value, payload: &Value, sink: LogSink) -> Result<bool,String> {
    let kind = step.get("integration").and_then(|v| v.as_str()).unwrap_or("");
    let cfg = step.get("config").cloned().unwrap_or(json!({}));
    let get = |k:&str| cfg.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let allow_private = step.get("allow_private").and_then(|v| v.as_bool()).unwrap_or(false);
    let (method, url, headers, body): (&str, String, Vec<(String,String)>, Option<String>) = match kind {
        "pagerduty" => {
            let action = step.get("action").and_then(|v| v.as_str()).unwrap_or("trigger");
            ("POST", "https://events.pagerduty.com/v2/enqueue".into(),
             vec![("Content-Type".into(),"application/json".into())],
             Some(json!({"routing_key":get("routing_key"),"event_action":action,
                         "dedup_key":step.get("dedup_key").cloned().unwrap_or(json!(payload["run_id"])),
                         "payload":{"summary":step.get("summary").cloned().unwrap_or(json!("RunForge run")),"source":"runforge","severity":"error"}}).to_string()))
        }
        "servicenow" => {
            let table = step.get("table").and_then(|v| v.as_str()).unwrap_or("incident");
            let auth = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, format!("{}:{}", get("username"), get("password")));
            ("POST", format!("{}/api/now/table/{}", get("instance_url"), table),
             vec![("Content-Type".into(),"application/json".into()),("Authorization".into(),format!("Basic {auth}"))],
             Some(step.get("fields").cloned().unwrap_or(json!({"short_description":"RunForge"})).to_string()))
        }
        "datadog" => ("POST", format!("https://api.{}/api/v1/events", if get("site").is_empty() {"datadoghq.com".into()} else {get("site")}),
            vec![("Content-Type".into(),"application/json".into()),("DD-API-KEY".into(),get("api_key"))],
            Some(json!({"title":step.get("title").cloned().unwrap_or(json!("RunForge")),"text":step.get("text").cloned().unwrap_or(json!("")),"alert_type":"info"}).to_string())),
        "github" => ("POST", format!("https://api.github.com/repos/{}/dispatches", get("repo")),
            vec![("Accept".into(),"application/vnd.github+json".into()),("Authorization".into(),format!("Bearer {}", get("token")))],
            Some(json!({"event_type":step.get("event_type").cloned().unwrap_or(json!("runforge"))}).to_string())),
        "vmware" => {
            // vCenter REST session creation (config/test action)
            let auth = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, format!("{}:{}", get("username"), get("password")));
            ("POST", format!("{}/api/session", get("vcenter_url")),
             vec![("Authorization".into(),format!("Basic {auth}"))], None)
        }
        "sns" => {
            let region = if get("region").is_empty() {"us-east-1".into()} else {get("region")};
            let url = format!("https://sns.{region}.amazonaws.com/");
            let form = format!("Action=Publish&TopicArn={}&Message={}&Version=2010-03-31",
                urlencode(&get("topic_arn")), urlencode(step.get("message").and_then(|v| v.as_str()).unwrap_or("RunForge")));
            let headers = sigv4_headers(&get("access_key"), &get("secret_key"), &region, "sns", "POST", &url, &form,
                &[("content-type".into(),"application/x-www-form-urlencoded".into())]);
            let (status, _) = http_send("POST", &url, &headers, Some(&form), false)?;
            sink("stdout", &format!("SNS publish HTTP {status}"));
            return Ok((200..300).contains(&status));
        }
        _ => return Err(format!("unknown integration {kind}")),
    };
    let (status, resp) = http_send(method, &url, &headers, body.as_deref(), allow_private)?;
    sink("stdout", &format!("{kind} HTTP {status} {}", resp.chars().take(500).collect::<String>()));
    Ok((200..300).contains(&status))
}

/// S3-compatible log offload (SigV4 PUT), redacted logs only.
pub fn s3_offload(state: &AppState, run_id: &str, bucket: &str) {
    let endpoint = state.setting("s3_endpoint").and_then(|v| v.as_str().map(|s| s.to_string())).unwrap_or_else(|| "https://s3.amazonaws.com".into());
    let region = state.setting("s3_region").and_then(|v| v.as_str().map(|s| s.to_string())).unwrap_or_else(|| "us-east-1".into());
    let access = state.setting("s3_access_key").and_then(|v| v.as_str().map(|s| s.to_string())).unwrap_or_default();
    let secret = state.setting("s3_secret_key").and_then(|v| v.as_str().map(|s| s.to_string())).unwrap_or_default();
    if access.is_empty() { return; }
    let logs = {
        let db = state.db.lock();
        let mut stmt = match db.prepare("SELECT line FROM run_logs WHERE run_id=?1 ORDER BY seq") { Ok(s)=>s, Err(_)=>return };
        stmt.query_map(params![run_id], |r| r.get::<_,String>(0)).map(|rows| rows.flatten().collect::<Vec<_>>().join("\n")).unwrap_or_default()
    };
    let url = format!("{endpoint}/{bucket}/runforge-logs/{run_id}.log");
    let headers = sigv4_headers(&access, &secret, &region, "s3", "PUT", &url, &logs, &[("content-type".into(),"text/plain".into())]);
    let _ = http_send("PUT", &url, &headers, Some(&logs), state.setting_bool("allow_private_urls", false));
}
