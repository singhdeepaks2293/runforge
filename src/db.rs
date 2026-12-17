//! Database, state, audit hash-chain, entities, RBAC.
use crate::util::*;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// DB mutex with holder diagnostics: if a lock wait exceeds 5s, log who holds it.
/// Prevents silent wedges from being undebuggable.
pub struct DbLock { inner: Mutex<Connection>, holder: Mutex<Option<String>> }
pub struct DbGuard<'a> { guard: std::sync::MutexGuard<'a, Connection>, holder: &'a Mutex<Option<String>> }
impl std::ops::Deref for DbGuard<'_> { type Target = Connection; fn deref(&self) -> &Connection { &self.guard } }
impl std::ops::DerefMut for DbGuard<'_> { fn deref_mut(&mut self) -> &mut Connection { &mut self.guard } }
impl Drop for DbGuard<'_> { fn drop(&mut self) { if let Ok(mut h) = self.holder.lock() { *h = None; } } }
impl DbLock {
    pub fn new(conn: Connection) -> Self { Self { inner: Mutex::new(conn), holder: Mutex::new(None) } }
    #[track_caller]
    pub fn lock(&self) -> DbGuard<'_> {
        let caller = std::panic::Location::caller();
        let started = std::time::Instant::now();
        loop {
            match self.inner.try_lock() {
                Ok(guard) => {
                    if let Ok(mut h) = self.holder.lock() {
                        *h = Some(format!("{}:{} thread {:?}", caller.file(), caller.line(), std::thread::current().id()));
                    }
                    return DbGuard { guard, holder: &self.holder };
                }
                Err(std::sync::TryLockError::WouldBlock) => {
                    if started.elapsed().as_secs() >= 5 {
                        let holder = self.holder.lock().map(|h| h.clone()).unwrap_or_default();
                        eprintln!("[runforge] DB lock wait >5s at {}:{} holder={:?}", caller.file(), caller.line(), holder);
                        // fall through to blocking lock
                        let guard = self.inner.lock().unwrap();
                        if let Ok(mut h) = self.holder.lock() { *h = Some(format!("{}:{}", caller.file(), caller.line())); }
                        return DbGuard { guard, holder: &self.holder };
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                Err(std::sync::TryLockError::Poisoned(e)) => {
                    let guard = e.into_inner();
                    return DbGuard { guard, holder: &self.holder };
                }
            }
        }
    }
}
#[derive(Clone)]
pub struct AppState {
    pub db: Arc<DbLock>,
    pub data_dir: PathBuf,
    pub master_key: Arc<[u8;32]>,
    pub ui_enabled: bool,
    pub instance_id: String,
}
impl AppState {
    pub fn project_dir(&self, pid: &str) -> PathBuf { self.data_dir.join("projects").join(pid) }
    pub fn setting(&self, key: &str) -> Option<Value> {
        let db = self.db.lock();
        db.query_row("SELECT value FROM settings WHERE key=?1", params![key], |r| r.get::<_,String>(0)).ok()
            .and_then(|s| serde_json::from_str(&s).ok())
    }
    pub fn setting_bool(&self, key: &str, default: bool) -> bool { self.setting(key).and_then(|v| v.as_bool()).unwrap_or(default) }
    pub fn set_setting(&self, key: &str, v: &Value) {
        let db = self.db.lock();
        let _ = db.execute("INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=?2", params![key, v.to_string()]);
    }
    pub fn audit(&self, actor: &str, action: &str, object: &str, detail: &Value) {
        let secrets = self.all_secret_values();
        let detail = redact_json(detail, &secrets);
        let db = self.db.lock();
        audit_conn(&db, actor, action, object, &detail);
        drop(db);
        // syslog forwarding (redacted), best-effort
        if let Some(target) = self.setting("syslog_target").and_then(|v| v.as_str().map(|s| s.to_string())) {
            let msg = format!("<134>runforge {} {} {} {}", actor, action, object, detail);
            std::thread::spawn(move || {
                if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") { let _ = sock.send_to(msg.as_bytes(), target); }
            });
        }
        if self.setting_bool("structured_logging", false) {
            println!("{}", json!({"ts": iso(now()), "actor": actor, "action": action, "object": object, "detail": detail}));
        }
    }
    /// All decryptable secret values, for redaction pipeline.
    pub fn all_secret_values(&self) -> Vec<String> {
        let db = self.db.lock();
        let mut out = Vec::new();
        if let Ok(mut stmt) = db.prepare("SELECT data_json FROM entities WHERE kind='key'") {
            if let Ok(rows) = stmt.query_map([], |r| r.get::<_,String>(0)) {
                for row in rows.flatten() {
                    if let Ok(v) = serde_json::from_str::<Value>(&row) {
                        collect_secrets(&v, &self.master_key, &mut out);
                    }
                }
            }
        }
        out
    }
}
pub fn collect_secrets(v: &Value, key: &[u8;32], out: &mut Vec<String>) {
    match v {
        Value::String(s) => { if is_encrypted(s) { if let Some(p) = decrypt(key, s) { if p.len() >= 4 { out.push(p); } } } }
        Value::Array(a) => a.iter().for_each(|x| collect_secrets(x, key, out)),
        Value::Object(o) => o.values().for_each(|x| collect_secrets(x, key, out)),
        _ => {}
    }
}
pub fn audit_conn(db: &Connection, actor: &str, action: &str, object: &str, detail: &Value) {
    let prev: String = db.query_row("SELECT hash FROM audit ORDER BY seq DESC LIMIT 1", [], |r| r.get(0)).unwrap_or_else(|_| "GENESIS".into());
    let ts = now();
    let hash = sha256hex(format!("{}|{}|{}|{}|{}|{}", prev, ts, actor, action, object, detail).as_bytes());
    let _ = db.execute("INSERT INTO audit(ts,actor,action,object,detail,prev_hash,hash) VALUES(?1,?2,?3,?4,?5,?6,?7)",
        params![ts, actor, action, object, detail.to_string(), prev, hash]);
}
pub fn verify_audit_chain(db: &Connection) -> bool {
    let mut stmt = match db.prepare("SELECT ts,actor,action,object,detail,prev_hash,hash FROM audit ORDER BY seq") { Ok(s)=>s, Err(_)=>return false };
    let rows = stmt.query_map([], |r| Ok((r.get::<_,i64>(0)?, r.get::<_,String>(1)?, r.get::<_,String>(2)?, r.get::<_,String>(3)?, r.get::<_,String>(4)?, r.get::<_,String>(5)?, r.get::<_,String>(6)?)));
    let mut prev = "GENESIS".to_string();
    if let Ok(rows) = rows { for row in rows.flatten() {
        let (ts,actor,action,object,detail,ph,hash) = row;
        if ph != prev { return false; }
        let expect = sha256hex(format!("{}|{}|{}|{}|{}|{}", prev, ts, actor, action, object, detail).as_bytes());
        // detail stored as JSON string; recompute with parsed value string form may differ — accept stored-form check:
        let expect2 = sha256hex(format!("{}|{}|{}|{}|{}|{}", prev, ts, actor, action, object,
            serde_json::from_str::<Value>(&detail).unwrap_or(Value::Null)).as_bytes());
        if hash != expect && hash != expect2 { return false; }
        prev = hash;
    } }
    true
}

pub const KINDS: &[(&str,&str)] = &[
    ("templates","template"),("inventories","inventory"),("variable-groups","variable_group"),
    ("keys","key"),("schedules","schedule"),("workflows","workflow"),("runners","runner"),
    ("hosts","host"),("webhooks","webhook"),("event-rules","event_rule"),
    ("secret-sources","secret_source"),("notifications","notification"),("hub-items","hub_item"),
    ("credential-types","credential_type"),("blackouts","blackout"),("node-sources","node_source"),
    ("integrations","integration"),
];
pub fn kind_of(path_kind: &str) -> Option<&'static str> { KINDS.iter().find(|(p,_)| *p==path_kind).map(|(_,k)| *k) }

pub fn open_db(data_dir: &PathBuf) -> Connection {
    std::fs::create_dir_all(data_dir).unwrap();
    std::fs::create_dir_all(data_dir.join("projects")).unwrap();
    std::fs::create_dir_all(data_dir.join("artifacts")).unwrap();
    std::fs::create_dir_all(data_dir.join("hub")).unwrap();
    let db = Connection::open(data_dir.join("runforge.db")).expect("open db");
    db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA busy_timeout=5000; PRAGMA foreign_keys=ON;").unwrap();
    db.execute_batch(SCHEMA).unwrap();
    db
}
const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS users(id TEXT PRIMARY KEY, username TEXT UNIQUE, password_hash TEXT, role TEXT, totp_secret TEXT, totp_enabled INTEGER DEFAULT 0, recovery_codes TEXT DEFAULT '[]', must_change INTEGER DEFAULT 0, failed_logins INTEGER DEFAULT 0, locked_until INTEGER DEFAULT 0, created INTEGER);
CREATE TABLE IF NOT EXISTS sessions(id TEXT PRIMARY KEY, user_id TEXT, csrf TEXT, expires INTEGER, created INTEGER);
CREATE TABLE IF NOT EXISTS api_tokens(id TEXT PRIMARY KEY, user_id TEXT, name TEXT, token_hash TEXT, scopes TEXT DEFAULT '[]', expires INTEGER DEFAULT 0, created INTEGER);
CREATE TABLE IF NOT EXISTS oauth_apps(id TEXT PRIMARY KEY, name TEXT, client_id TEXT UNIQUE, client_secret_hash TEXT, scopes TEXT DEFAULT '[]', user_id TEXT, created INTEGER);
CREATE TABLE IF NOT EXISTS roles(id TEXT PRIMARY KEY, name TEXT UNIQUE, permissions TEXT, created INTEGER);
CREATE TABLE IF NOT EXISTS projects(id TEXT PRIMARY KEY, name TEXT, data_json TEXT DEFAULT '{}', created INTEGER, updated INTEGER);
CREATE TABLE IF NOT EXISTS project_members(project_id TEXT, user_id TEXT, role TEXT, PRIMARY KEY(project_id,user_id));
CREATE TABLE IF NOT EXISTS entities(id TEXT PRIMARY KEY, project_id TEXT, kind TEXT, name TEXT, data_json TEXT DEFAULT '{}', created INTEGER, updated INTEGER);
CREATE INDEX IF NOT EXISTS idx_entities ON entities(project_id,kind);
CREATE TABLE IF NOT EXISTS runs(id TEXT PRIMARY KEY, project_id TEXT, template_id TEXT, workflow_id TEXT, kind TEXT, status TEXT, inputs_json TEXT DEFAULT '{}', summary_json TEXT DEFAULT '{}', fencing_gen INTEGER DEFAULT 0, lease_expiry INTEGER DEFAULT 0, claimed_by TEXT DEFAULT '', idempotency_key TEXT UNIQUE, parent_run_id TEXT DEFAULT '', step_state_json TEXT DEFAULT '{}', triggered_by TEXT DEFAULT '', priority INTEGER DEFAULT 0, created INTEGER, started INTEGER DEFAULT 0, finished INTEGER DEFAULT 0);
CREATE INDEX IF NOT EXISTS idx_runs_status ON runs(status,priority,created);
CREATE TABLE IF NOT EXISTS run_logs(run_id TEXT, seq INTEGER, ts INTEGER, stream TEXT, line TEXT, PRIMARY KEY(run_id,seq));
CREATE TABLE IF NOT EXISTS approvals(id TEXT PRIMARY KEY, run_id TEXT, project_id TEXT, node_id TEXT, status TEXT, decided_by TEXT DEFAULT '', nonce_hash TEXT, expires INTEGER, created INTEGER, decided INTEGER DEFAULT 0);
CREATE TABLE IF NOT EXISTS audit(seq INTEGER PRIMARY KEY AUTOINCREMENT, ts INTEGER, actor TEXT, action TEXT, object TEXT, detail TEXT, prev_hash TEXT, hash TEXT);
CREATE TABLE IF NOT EXISTS tf_state(project_id TEXT, workspace TEXT, state_enc TEXT, lock_id TEXT DEFAULT '', lock_info TEXT DEFAULT '', lock_expiry INTEGER DEFAULT 0, version INTEGER DEFAULT 0, PRIMARY KEY(project_id,workspace));
CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT);
CREATE TABLE IF NOT EXISTS leader_lease(id INTEGER PRIMARY KEY CHECK(id=1), holder TEXT, expires INTEGER);
CREATE TABLE IF NOT EXISTS hosts_registry(project_id TEXT, host TEXT, last_outcome TEXT, ok INTEGER DEFAULT 0, changed INTEGER DEFAULT 0, failed INTEGER DEFAULT 0, unreachable INTEGER DEFAULT 0, last_seen INTEGER, PRIMARY KEY(project_id,host));
CREATE TABLE IF NOT EXISTS webhook_debug(id TEXT PRIMARY KEY, webhook_id TEXT, ts INTEGER, result TEXT, detail TEXT);
CREATE TABLE IF NOT EXISTS missed_fires(id TEXT PRIMARY KEY, schedule_id TEXT, project_id TEXT, ts INTEGER, reason TEXT);
CREATE TABLE IF NOT EXISTS notifications_outbox(id TEXT PRIMARY KEY, run_id TEXT, channel TEXT, payload TEXT, status TEXT, attempts INTEGER DEFAULT 0, next_try INTEGER, created INTEGER);
CREATE TABLE IF NOT EXISTS oidc_states(state TEXT PRIMARY KEY, nonce TEXT, verifier TEXT, expires INTEGER);
CREATE TABLE IF NOT EXISTS webhook_batches(batch_key TEXT, webhook_id TEXT, ts INTEGER, PRIMARY KEY(batch_key,webhook_id));
"#;

#[derive(Clone, Debug)]
pub struct User { pub id: String, pub username: String, pub role: String, pub permissions: Vec<String>, pub must_change: bool }
pub fn builtin_perms(role: &str) -> Option<Vec<String>> {
    match role {
        "admin" => Some(vec!["*".into()]),
        "operator" => Some(vec!["read".into(),"write".into(),"run".into()]),
        "approver" => Some(vec!["read".into(),"approve".into()]),
        "viewer" => Some(vec!["read".into()]),
        _ => None,
    }
}
pub fn role_perms(db: &Connection, role: &str) -> Vec<String> {
    if let Some(p) = builtin_perms(role) { return p; }
    db.query_row("SELECT permissions FROM roles WHERE name=?1", params![role], |r| r.get::<_,String>(0)).ok()
        .and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok()).unwrap_or_default()
}
impl User {
    pub fn can(&self, state: &AppState, perm: &str, project_id: Option<&str>) -> bool {
        let has = |perms: &[String]| perms.iter().any(|p| p=="*" || p==perm);
        if has(&self.permissions) { return true; }
        if let Some(pid) = project_id {
            let db = state.db.lock();
            if let Ok(role) = db.query_row("SELECT role FROM project_members WHERE project_id=?1 AND user_id=?2", params![pid, self.id], |r| r.get::<_,String>(0)) {
                return has(&role_perms(&db, &role));
            }
        }
        false
    }
    pub fn to_json(&self) -> Value { json!({"id":self.id,"username":self.username,"role":self.role,"permissions":self.permissions,"must_change_password":self.must_change}) }
}

pub fn entity_json(id:&str,pid:&str,kind:&str,name:&str,data:Value,created:i64,updated:i64) -> Value {
    json!({"id":id,"project_id":pid,"kind":kind,"name":name,"data":data,"created":created,"updated":updated})
}
/// Mask secret fields in entity data for API return / export.
pub fn mask_entity_data(kind: &str, data: &Value) -> Value {
    let mut d = data.clone();
    fn mask(v: &mut Value) {
        match v {
            Value::Object(o) => { for (k,val) in o.iter_mut() {
                let lk = k.to_lowercase();
                if lk == "secret_env" { continue; } // references by key name
                if lk == "secret_env" { continue; } // env->key-name references, not secret values
                if (lk.contains("secret")||lk.contains("password")||lk.contains("token")||lk.contains("private_key")) && val.is_string() && !val.as_str().unwrap_or("").is_empty() {
                    *val = Value::String("***".into());
                } else { mask(val); }
            } }
            Value::Array(a) => a.iter_mut().for_each(mask),
            _ => {}
        }
    }
    mask(&mut d);
    if kind == "runner" { if let Some(o)=d.as_object_mut() { o.remove("credential_hash"); o.remove("enrollment_token_hash"); } }
    d
}
/// Encrypt secret-looking string fields before storing entity.
pub fn encrypt_entity_data(key: &[u8;32], data: &Value) -> Value {
    let mut d = data.clone();
    fn enc(key:&[u8;32], v: &mut Value) {
        match v {
            Value::Object(o) => { for (k,val) in o.iter_mut() {
                let lk = k.to_lowercase();
                if lk == "secret_env" { continue; } // references by key name
                if (lk.contains("secret")||lk.contains("password")||lk.contains("private_key")||lk=="token") && val.is_string() {
                    let s = val.as_str().unwrap();
                    if !s.is_empty() && s != "***" && !is_encrypted(s) { *val = Value::String(encrypt(key, s)); continue; }
                }
                enc(key, val);
            } }
            Value::Array(a) => a.iter_mut().for_each(|x| enc(key,x)),
            _ => {}
        }
    }
    enc(key, &mut d); d
}
pub fn get_entity(db: &Connection, pid: &str, kind: &str, eid: &str) -> Option<(String, Value)> {
    db.query_row("SELECT name,data_json FROM entities WHERE id=?1 AND project_id=?2 AND kind=?3", params![eid,pid,kind],
        |r| Ok((r.get::<_,String>(0)?, r.get::<_,String>(1)?))).ok()
        .map(|(n,d)| (n, serde_json::from_str(&d).unwrap_or(json!({}))))
}
pub fn find_entity_by_name(db: &Connection, pid: &str, kind: &str, name: &str) -> Option<(String,String,Value)> {
    db.query_row("SELECT id,name,data_json FROM entities WHERE project_id=?1 AND kind=?2 AND name=?3", params![pid,kind,name],
        |r| Ok((r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,String>(2)?))).ok()
        .map(|(i,n,d)| (i,n,serde_json::from_str(&d).unwrap_or(json!({}))))
}
pub fn load_master_key(data_dir: &PathBuf) -> [u8;32] {
    if let Ok(env) = std::env::var("RUNFORGE_MASTER_KEY") {
        if let Ok(bytes) = hex::decode(env.trim()) { if bytes.len()==32 { let mut k=[0u8;32]; k.copy_from_slice(&bytes); return k; } }
        // passphrase -> derive
        let h = sha2::Sha256::digest(env.as_bytes()); let mut k=[0u8;32]; k.copy_from_slice(&h); return k;
    }
    let path = data_dir.join("master.key");
    if let Ok(content) = std::fs::read_to_string(&path) {
        if let Ok(bytes) = hex::decode(content.trim()) { if bytes.len()==32 { let mut k=[0u8;32]; k.copy_from_slice(&bytes); return k; } }
    }
    let mut k=[0u8;32]; rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut k);
    let _ = write_0600(&path, hex::encode(k).as_bytes());
    eprintln!("[runforge] generated master key at {} — back it up in a vault; lose it = lose keystore", path.display());
    k
}
use sha2::Digest as _;

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn audit_chain_and_fencing_claim() {
        let dir = std::env::temp_dir().join(format!("rf-db-{}", id()));
        let db = open_db(&dir);
        audit_conn(&db, "admin", "login", "user:admin", &json!({"ok":true}));
        audit_conn(&db, "admin", "run.create", "run:1", &json!({}));
        assert!(verify_audit_chain(&db));
        // atomic claim: second claim of same run affects 0 rows
        db.execute("INSERT INTO runs(id,project_id,kind,status,created) VALUES('r1','p1','template','queued',1)", []).unwrap();
        let claim = |db:&Connection, who:&str| db.execute("UPDATE runs SET status='running',claimed_by=?1,fencing_gen=fencing_gen+1,lease_expiry=?2 WHERE id='r1' AND status='queued'", params![who, now()+60]).unwrap();
        assert_eq!(claim(&db,"a"),1); assert_eq!(claim(&db,"b"),0);
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test] fn mask_and_encrypt() {
        let key=[3u8;32];
        let d = encrypt_entity_data(&key, &json!({"secret":"hunter2","user":"bob"}));
        assert!(!d.to_string().contains("hunter2"));
        let m = mask_entity_data("key", &d);
        assert_eq!(m["secret"], "***");
    }
}
