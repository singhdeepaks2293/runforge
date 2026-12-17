//! REST API (API-first: UI is only a client), auth, RBAC, OpenAPI.
use crate::db::*;
use crate::exec::*;
use crate::integrations;
use crate::util::*;
use argon2::{password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString}, Argon2};
use axum::{body::Bytes, extract::{Path, Query, State}, http::{header, HeaderMap, Method, StatusCode},
           response::{Html, IntoResponse, Response}, routing::{any, delete, get, post, put}, Json, Router};
use rand::rngs::OsRng;
use rusqlite::params;
use serde_json::{json, Map, Value};
use std::collections::HashMap;

pub const ROUTES: &[(&str,&str)] = &[
    ("GET","/"),("GET","/healthz"),("GET","/readyz"),("GET","/metrics"),
    ("GET","/api/openapi.json"),("GET","/api/capabilities"),("GET","/api/analytics"),
    ("GET","/api/system-report"),("GET","/api/settings"),("PUT","/api/settings"),
    ("POST","/api/auth/login"),("POST","/api/auth/logout"),("GET","/api/auth/me"),
    ("POST","/api/auth/totp/setup"),("POST","/api/auth/totp/enable"),
    ("GET","/api/auth/oidc/login"),("GET","/api/auth/oidc/callback"),
    ("POST","/api/oauth/token"),("GET","/api/oauth/apps"),("POST","/api/oauth/apps"),
    ("GET","/api/users"),("POST","/api/users"),("PUT","/api/users/{id}"),("DELETE","/api/users/{id}"),
    ("GET","/api/roles"),("POST","/api/roles"),("PUT","/api/roles/{id}"),("DELETE","/api/roles/{id}"),
    ("GET","/api/tokens"),("POST","/api/tokens"),("DELETE","/api/tokens/{id}"),
    ("GET","/api/projects"),("POST","/api/projects"),("GET","/api/projects/{id}"),
    ("PUT","/api/projects/{id}"),("DELETE","/api/projects/{id}"),
    ("GET","/api/projects/{id}/members"),("POST","/api/projects/{id}/members"),
    ("GET","/api/projects/{id}/export"),("POST","/api/projects/import"),
    ("GET","/api/projects/{pid}/{kind}"),("POST","/api/projects/{pid}/{kind}"),
    ("GET","/api/projects/{pid}/{kind}/{id}"),("PUT","/api/projects/{pid}/{kind}/{id}"),("DELETE","/api/projects/{pid}/{kind}/{id}"),
    ("POST","/api/projects/{pid}/templates/{id}/run"),("POST","/api/projects/{pid}/workflows/{id}/run"),
    ("POST","/api/projects/{pid}/schedules/{id}/run-now"),("POST","/api/projects/{pid}/inventories/{id}/sync"),
    ("POST","/api/projects/{pid}/hosts/{id}/health-check"),("POST","/api/projects/{pid}/secret-sources/{id}/sync"),
    ("POST","/api/projects/{pid}/hub-items/{id}/approve"),("GET","/api/projects/{pid}/hub-items/{id}/verify"),
    ("POST","/api/projects/{pid}/hub-items/{id}/upload"),("GET","/api/projects/{pid}/hub-items/{id}/download"),
    ("GET","/api/projects/{pid}/files"),("GET","/api/projects/{pid}/files/content"),
    ("PUT","/api/projects/{pid}/files/content"),("DELETE","/api/projects/{pid}/files/content"),
    ("POST","/api/projects/{pid}/upload-zip"),
    ("GET","/api/runs"),("GET","/api/runs/{id}"),("GET","/api/runs/{id}/logs"),("GET","/api/runs/{id}/log.txt"),
    ("POST","/api/runs/{id}/cancel"),("POST","/api/runs/{id}/relaunch"),
    ("POST","/api/runs/{id}/resume"),("POST","/api/runs/{id}/retry-failed"),
    ("GET","/api/approvals"),("POST","/api/approvals/{id}/decide"),
    ("GET","/api/audit"),("GET","/api/audit/export"),
    ("GET","/api/hosts-registry"),("GET","/api/missed-fires"),("GET","/api/webhook-debug"),
    ("GET","/api/notifications-outbox"),
    ("POST","/api/acl/evaluate"),("GET","/api/acl/export"),("POST","/api/acl/import"),
    ("POST","/api/backup"),("POST","/api/restore"),
    ("POST","/api/dr/push"),("POST","/api/dr/pull"),
    ("POST","/api/master-key/rotate"),("POST","/api/master-key/export"),
    ("POST","/api/hooks/{id}"),("POST","/api/callback/{pid}/{template_id}"),
    ("POST","/api/runner/register"),("POST","/api/runner/claim"),("POST","/api/runner/heartbeat"),
    ("POST","/api/runner/logs"),("POST","/api/runner/complete"),("GET","/api/runner/cancel-check"),
    ("GET","/api/tf/{pid}/{workspace}/state"),("POST","/api/tf/{pid}/{workspace}/state"),
    ("LOCK","/api/tf/{pid}/{workspace}/lock"),("UNLOCK","/api/tf/{pid}/{workspace}/lock"),
    ("POST","/api/tf/{pid}/{workspace}/force-unlock"),
];
pub fn openapi() -> Value {
    let mut paths = Map::new();
    for (method, path) in ROUTES {
        let entry = paths.entry(path.to_string()).or_insert_with(|| json!({}));
        entry[method.to_lowercase()] = json!({"summary": format!("{method} {path}"), "responses":{"200":{"description":"OK"},"401":{"description":"Unauthorized"},"403":{"description":"Forbidden"}}});
    }
    json!({"openapi":"3.0.3","info":{"title":"RunForge API","version":"0.1.0",
        "description":"API-first: every UI action is an open REST API. Auth: session cookie + X-CSRF-Token, or Bearer API token."},
        "paths": paths})
}
pub fn hash_password(pw: &str) -> String {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default().hash_password(pw.as_bytes(), &salt).map(|h| h.to_string()).unwrap_or_default()
}
pub fn verify_password(pw: &str, hash: &str) -> bool {
    PasswordHash::new(hash).map(|h| Argon2::default().verify_password(pw.as_bytes(), &h).is_ok()).unwrap_or(false)
}
fn err(status: StatusCode, msg: &str) -> Response { (status, Json(json!({"error":msg}))).into_response() }
fn ok(v: Value) -> Response { Json(v).into_response() }

#[derive(Clone, PartialEq)]
enum AuthKind { Cookie, Bearer, Proxy }
struct Authed { user: User, kind: AuthKind, csrf: String }
fn authenticate(state: &AppState, headers: &HeaderMap) -> Result<Authed, Response> {
    // Bearer API token
    if let Some(auth) = headers.get("authorization").and_then(|v| v.to_str().ok()) {
        if let Some(tok) = auth.strip_prefix("Bearer ") {
            let hash = sha256hex(tok.as_bytes());
            let db = state.db.lock();
            let row = db.query_row("SELECT u.id,u.username,u.role,u.must_change,t.scopes,t.expires FROM api_tokens t JOIN users u ON u.id=t.user_id WHERE t.token_hash=?1",
                params![hash], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,i64>(3)?,r.get::<_,String>(4)?,r.get::<_,i64>(5)?)));
            if let Ok((uid, username, role, must, scopes, expires)) = row {
                if expires > 0 && expires < now() { return Err(err(StatusCode::UNAUTHORIZED, "token expired")); }
                let scope_list: Vec<String> = serde_json::from_str(&scopes).unwrap_or_default();
                let mut perms = role_perms(&db, &role);
                if !scope_list.is_empty() && !perms.contains(&"*".to_string()) {
                    perms.retain(|p| scope_list.contains(p));
                } else if !scope_list.is_empty() {
                    perms = scope_list;
                }
                return Ok(Authed{user: User{id:uid,username,role,permissions:perms,must_change:must!=0}, kind: AuthKind::Bearer, csrf: String::new()});
            }
            return Err(err(StatusCode::UNAUTHORIZED, "invalid token"));
        }
    }
    // Trusted proxy header auth (SAML via oauth2-proxy/Authelia, config-only)
    if state.setting_bool("trusted_proxy_header_auth", false) {
        if let Some(username) = headers.get("x-remote-user").and_then(|v| v.to_str().ok()) {
            let groups = headers.get("x-remote-groups").and_then(|v| v.to_str().ok()).unwrap_or("");
            let role = map_groups_to_role(state, groups);
            let db = state.db.lock();
            let uid: String = db.query_row("SELECT id FROM users WHERE username=?1", params![username], |r| r.get(0))
                .unwrap_or_else(|_| { let uid = id();
                    let _ = db.execute("INSERT INTO users(id,username,password_hash,role,created) VALUES(?1,?2,'',?3,?4)", params![uid, username, role, now()]);
                    uid });
            let perms = role_perms(&db, &role);
            return Ok(Authed{user: User{id:uid,username:username.into(),role,permissions:perms,must_change:false}, kind: AuthKind::Proxy, csrf: String::new()});
        }
    }
    // Session cookie
    let cookie = headers.get("cookie").and_then(|v| v.to_str().ok()).unwrap_or("");
    let session_id = cookie.split(';').filter_map(|p| p.trim().strip_prefix("rf_session=")).next().unwrap_or("");
    if !session_id.is_empty() {
        let db = state.db.lock();
        let row = db.query_row("SELECT u.id,u.username,u.role,u.must_change,s.csrf,s.expires FROM sessions s JOIN users u ON u.id=s.user_id WHERE s.id=?1",
            params![session_id], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,i64>(3)?,r.get::<_,String>(4)?,r.get::<_,i64>(5)?)));
        if let Ok((uid, username, role, must, csrf, expires)) = row {
            if expires < now() { return Err(err(StatusCode::UNAUTHORIZED, "session expired")); }
            let perms = role_perms(&db, &role);
            return Ok(Authed{user: User{id:uid,username,role,permissions:perms,must_change:must!=0}, kind: AuthKind::Cookie, csrf});
        }
    }
    Err(err(StatusCode::UNAUTHORIZED, "authentication required"))
}
fn map_groups_to_role(state: &AppState, groups: &str) -> String {
    if let Some(mapping) = state.setting("idp_group_mapping").and_then(|v| v.as_object().cloned()) {
        for g in groups.split(',') {
            if let Some(role) = mapping.get(g.trim()).and_then(|v| v.as_str()) { return role.to_string(); }
        }
    }
    "viewer".into()
}
fn require(state: &AppState, headers: &HeaderMap, method: &Method, perm: &str, pid: Option<&str>) -> Result<Authed, Response> {
    let authed = authenticate(state, headers)?;
    if authed.kind == AuthKind::Cookie && *method != Method::GET {
        let csrf = headers.get("x-csrf-token").and_then(|v| v.to_str().ok()).unwrap_or("");
        if !ct_eq(csrf, &authed.csrf) { return Err(err(StatusCode::FORBIDDEN, "CSRF token missing/invalid")); }
    }
    if !authed.user.can(state, perm, pid) {
        state.audit(&authed.user.username, "authz.denied", &format!("perm:{perm}"), &json!({"project_id":pid}));
        return Err(err(StatusCode::FORBIDDEN, &format!("permission '{perm}' required")));
    }
    Ok(authed)
}
fn create_session(state: &AppState, user_id: &str) -> (String, String) {
    let sid = token(); let csrf = token();
    let db = state.db.lock();
    let _ = db.execute("INSERT INTO sessions(id,user_id,csrf,expires,created) VALUES(?1,?2,?3,?4,?5)",
        params![sid, user_id, csrf, now()+86400*7, now()]);
    (sid, csrf)
}
fn session_cookie(sid: &str) -> String { format!("rf_session={sid}; HttpOnly; SameSite=Lax; Path=/; Max-Age=604800") }

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(ui_index))
        .route("/healthz", get(|| async { ok(json!({"status":"ok"})) }))
        .route("/readyz", get(readyz))
        .route("/metrics", get(metrics))
        .route("/api/openapi.json", get(|| async { ok(openapi()) }))
        .route("/api/capabilities", get(capabilities))
        .route("/api/analytics", get(analytics))
        .route("/api/system-report", get(system_report))
        .route("/api/settings", get(get_settings).put(put_settings))
        .route("/api/auth/login", post(login))
        .route("/api/auth/logout", post(logout))
        .route("/api/auth/me", get(me))
        .route("/api/auth/totp/setup", post(totp_setup))
        .route("/api/auth/totp/enable", post(totp_enable))
        .route("/api/auth/oidc/login", get(oidc_login))
        .route("/api/auth/oidc/callback", get(oidc_callback))
        .route("/api/oauth/token", post(oauth_token))
        .route("/api/oauth/apps", get(list_oauth_apps).post(create_oauth_app))
        .route("/api/users", get(list_users).post(create_user))
        .route("/api/users/:id", put(update_user).delete(delete_user))
        .route("/api/roles", get(list_roles).post(create_role))
        .route("/api/roles/:id", put(update_role).delete(delete_role))
        .route("/api/tokens", get(list_tokens).post(create_token))
        .route("/api/tokens/:id", delete(delete_token))
        .route("/api/projects", get(list_projects).post(create_project))
        .route("/api/projects/import", post(import_project))
        .route("/api/projects/:id", get(get_project).put(update_project).delete(delete_project))
        .route("/api/projects/:id/members", get(list_members).post(add_member))
        .route("/api/projects/:id/export", get(export_project))
        .route("/api/projects/:pid/templates/:id/run", post(run_template))
        .route("/api/projects/:pid/workflows/:id/run", post(run_workflow))
        .route("/api/projects/:pid/schedules/:id/run-now", post(schedule_run_now))
        .route("/api/projects/:pid/inventories/:id/sync", post(inventory_sync))
        .route("/api/projects/:pid/hosts/:id/health-check", post(host_health))
        .route("/api/projects/:pid/secret-sources/:id/sync", post(secret_sync))
        .route("/api/projects/:pid/hub-items/:id/approve", post(hub_approve))
        .route("/api/projects/:pid/hub-items/:id/verify", get(hub_verify))
        .route("/api/projects/:pid/hub-items/:id/upload", post(hub_upload))
        .route("/api/projects/:pid/hub-items/:id/download", get(hub_download))
        .route("/api/projects/:pid/files", get(list_files))
        .route("/api/projects/:pid/files/content", get(read_file).put(write_file).delete(delete_file))
        .route("/api/projects/:pid/upload-zip", post(upload_zip))
        .route("/api/projects/:pid/:kind", get(list_entities).post(create_entity))
        .route("/api/projects/:pid/:kind/:id", get(get_entity_h).put(update_entity).delete(delete_entity))
        .route("/api/runs", get(list_runs))
        .route("/api/runs/:id", get(get_run))
        .route("/api/runs/:id/logs", get(run_logs))
        .route("/api/runs/:id/log.txt", get(run_log_txt))
        .route("/api/runs/:id/cancel", post(run_cancel))
        .route("/api/runs/:id/relaunch", post(run_relaunch))
        .route("/api/runs/:id/resume", post(run_resume))
        .route("/api/runs/:id/retry-failed", post(run_retry_failed))
        .route("/api/approvals", get(list_approvals))
        .route("/api/approvals/:id/decide", post(decide_approval))
        .route("/api/audit", get(list_audit))
        .route("/api/audit/export", get(export_audit))
        .route("/api/hosts-registry", get(hosts_registry))
        .route("/api/missed-fires", get(missed_fires))
        .route("/api/webhook-debug", get(webhook_debug))
        .route("/api/notifications-outbox", get(notifications_outbox))
        .route("/api/acl/evaluate", post(acl_evaluate))
        .route("/api/acl/export", get(acl_export))
        .route("/api/acl/import", post(acl_import))
        .route("/api/backup", post(backup))
        .route("/api/restore", post(restore))
        .route("/api/dr/push", post(dr_push))
        .route("/api/dr/pull", post(dr_pull))
        .route("/api/master-key/rotate", post(master_key_rotate))
        .route("/api/master-key/export", post(master_key_export))
        .route("/api/hooks/:id", post(webhook_inbound))
        .route("/api/callback/:pid/:template_id", post(provisioning_callback))
        .route("/api/runner/register", post(runner_register))
        .route("/api/runner/claim", post(runner_claim))
        .route("/api/runner/heartbeat", post(runner_heartbeat))
        .route("/api/runner/logs", post(runner_logs))
        .route("/api/runner/complete", post(runner_complete))
        .route("/api/runner/cancel-check", get(runner_cancel_check))
        .route("/api/tf/:pid/:workspace/state", get(tf_get_state).post(tf_post_state))
        .route("/api/tf/:pid/:workspace/lock", any(tf_lock))
        .route("/api/tf/:pid/:workspace/force-unlock", post(tf_force_unlock))
        .with_state(state)
}
async fn ui_index(State(state): State<AppState>) -> Response {
    if !state.ui_enabled { return err(StatusCode::NOT_FOUND, "UI disabled (--no-ui); API is fully available under /api"); }
    Html(crate::ui::UI_HTML).into_response()
}
async fn readyz(State(state): State<AppState>) -> Response {
    let db = state.db.lock();
    match db.query_row("SELECT 1", [], |r| r.get::<_,i64>(0)) {
        Ok(_) => ok(json!({"status":"ready"})),
        Err(e) => err(StatusCode::SERVICE_UNAVAILABLE, &e.to_string()),
    }
}
async fn metrics(State(state): State<AppState>) -> Response {
    let db = state.db.lock();
    let count = |sql:&str| db.query_row(sql, [], |r| r.get::<_,i64>(0)).unwrap_or(0);
    let body = format!("# HELP runforge_runs_total Runs by status\n# TYPE runforge_runs_total gauge\n\
        runforge_runs_total{{status=\"queued\"}} {}\nrunforge_runs_total{{status=\"running\"}} {}\n\
        runforge_runs_total{{status=\"success\"}} {}\nrunforge_runs_total{{status=\"failed\"}} {}\n\
        runforge_projects {}\nrunforge_users {}\nrunforge_audit_events {}\n",
        count("SELECT COUNT(*) FROM runs WHERE status='queued'"),
        count("SELECT COUNT(*) FROM runs WHERE status IN ('running','waiting_approval')"),
        count("SELECT COUNT(*) FROM runs WHERE status='success'"),
        count("SELECT COUNT(*) FROM runs WHERE status='failed'"),
        count("SELECT COUNT(*) FROM projects"), count("SELECT COUNT(*) FROM users"),
        count("SELECT COUNT(*) FROM audit"));
    ([(header::CONTENT_TYPE, "text/plain")], body).into_response()
}
fn capabilities_json(state: &AppState) -> Value {
    let cap = |bin:&str| json!({"available": which(bin).is_some(), "binary": bin});
    json!({
        "version":"0.1.0","ui_enabled":state.ui_enabled,"instance_id":state.instance_id,
        "local_execution_warning":"Server-local execution is dev mode: templates run as the server user. Use runners + Docker/K8s executors for production.",
        "executors":{"local":true,"docker":cap("docker"),"kubernetes":cap("kubectl"),"ssh":cap("ssh")},
        "tools":{"ansible":cap("ansible-playbook"),"terraform":cap("terraform"),"tofu":cap("tofu"),"python3":cap("python3"),"pwsh":cap("pwsh")},
        "features":{"git":"deferred (owner: build later)","saml":"config-only via trusted proxy header auth",
            "cross_host_ha":"config-only/deferred (same-host takeover implemented)","oci_galaxy_hub":"config-only",
            "eda":"webhook-triggered implemented; full rulebook activations deferred","mesh":"lightweight relay hop, not receptor parity"}
    })
}
async fn capabilities(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "read", None) { return r; }
    ok(capabilities_json(&state))
}

// ---------- Auth ----------
async fn login(State(state): State<AppState>, Json(body): Json<Value>) -> Response {
    let username = body["username"].as_str().unwrap_or("");
    let password = body["password"].as_str().unwrap_or("");
    let row = { let db = state.db.lock();
        db.query_row("SELECT id,password_hash,role,must_change,totp_secret,totp_enabled,failed_logins,locked_until,recovery_codes FROM users WHERE username=?1",
            params![username], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,i64>(3)?,
                r.get::<_,Option<String>>(4)?,r.get::<_,i64>(5)?,r.get::<_,i64>(6)?,r.get::<_,i64>(7)?,r.get::<_,String>(8)?))).ok() };
    let (uid, role, must) = match row {
        Some((uid, hash, role, must, totp_secret, totp_enabled, failed, locked_until, recovery)) => {
            if locked_until > now() { return err(StatusCode::TOO_MANY_REQUESTS, "account locked; try later"); }
            if !verify_password(password, &hash) {
                let db = state.db.lock();
                let _ = db.execute("UPDATE users SET failed_logins=?1,locked_until=?2 WHERE id=?3",
                    params![failed+1, if failed+1>=5 {now()+300} else {0}, uid]);
                drop(db);
                state.audit(username, "auth.login_failed", &format!("user:{username}"), &json!({}));
                return err(StatusCode::UNAUTHORIZED, "invalid credentials");
            }
            if totp_enabled != 0 {
                let code = body["totp"].as_str().unwrap_or("");
                let secret = totp_secret.clone().unwrap_or_default();
                let plain_secret = if is_encrypted(&secret) { decrypt(&state.master_key, &secret).unwrap_or_default() } else { secret };
                let recovery_ok = {
                    let codes: Vec<String> = serde_json::from_str(&recovery).unwrap_or_default();
                    codes.iter().any(|c| ct_eq(c, &sha256hex(code.as_bytes())))
                };
                if !totp_verify(&plain_secret, code) && !recovery_ok {
                    return err(StatusCode::UNAUTHORIZED, "TOTP code required/invalid");
                }
            }
            (uid, role, must)
        }
        None => {
            // LDAP fallback if configured
            match ldap_login(&state, username, password) {
                Ok(role) => {
                    let uid = id();
                    let db = state.db.lock();
                    let _ = db.execute("INSERT INTO users(id,username,password_hash,role,created) VALUES(?1,?2,'',?3,?4)", params![uid, username, role, now()]);
                    (uid, role, 0)
                }
                Err(_) => { state.audit(username, "auth.login_failed", &format!("user:{username}"), &json!({}));
                            return err(StatusCode::UNAUTHORIZED, "invalid credentials"); }
            }
        }
    };
    { let db = state.db.lock();
      let _ = db.execute("UPDATE users SET failed_logins=0,locked_until=0 WHERE id=?1", params![uid]); }
    let (sid, csrf) = create_session(&state, &uid);
    state.audit(username, "auth.login", &format!("user:{username}"), &json!({}));
    let perms = { let db = state.db.lock(); role_perms(&db, &role) };
    let user = User{id:uid,username:username.into(),role,permissions:perms,must_change:must!=0};
    ([(header::SET_COOKIE, session_cookie(&sid))], Json(json!({"user":user.to_json(),"csrf_token":csrf}))).into_response()
}
/// Minimal LDAP simple-bind (BER). Untested vs real AD; StartTLS flag is config (use ldaps://).
fn ldap_login(state: &AppState, username: &str, password: &str) -> Result<String,String> {
    let url = state.setting("ldap_url").and_then(|v| v.as_str().map(|s| s.to_string())).ok_or("ldap not configured")?;
    let base_dn = state.setting("ldap_base_dn").and_then(|v| v.as_str().map(|s| s.to_string())).unwrap_or_default();
    let bind_template = state.setting("ldap_bind_template").and_then(|v| v.as_str().map(|s| s.to_string()))
        .unwrap_or_else(|| "uid={username},{base}".into());
    let dn = bind_template.replace("{username}", username).replace("{base}", &base_dn);
    // parse ldap://host:port
    let rest = url.strip_prefix("ldap://").ok_or("only ldap:// supported in v0.1 (ldaps via stunnel/proxy)")?;
    let (host, port) = rest.rsplit_once(':').map(|(h,p)| (h.to_string(), p.parse::<u16>().unwrap_or(389)))
        .unwrap_or((rest.to_string(), 389));
    use std::io::{Read as _, Write as _};
    let mut stream = std::net::TcpStream::connect((host.as_str(), port)).map_err(|e| e.to_string())?;
    stream.set_read_timeout(Some(std::time::Duration::from_secs(5))).ok();
    fn ber_len(out: &mut Vec<u8>, len: usize) {
        if len < 128 { out.push(len as u8); } else { out.push(0x81); out.push(len as u8); }
    }
    fn ber(tag: u8, content: &[u8]) -> Vec<u8> { let mut o = vec![tag]; ber_len(&mut o, content.len()); o.extend(content); o }
    let mut bind_body = ber(0x02, &[3]); // version 3
    bind_body.extend(ber(0x04, dn.as_bytes()));
    bind_body.extend(ber(0x80, password.as_bytes())); // simple auth
    let mut msg_body = ber(0x02, &[1]); // message id
    msg_body.extend(ber(0x60, &bind_body)); // bind request
    let msg = ber(0x30, &msg_body);
    stream.write_all(&msg).map_err(|e| e.to_string())?;
    let mut buf = [0u8;256];
    let n = stream.read(&mut buf).map_err(|e| e.to_string())?;
    if n < 10 { return Err("ldap: short response".into()); }
    // BindResponse tag 0x61, result code enum after header
    let resp = &buf[..n];
    if let Some(pos) = resp.iter().position(|b| *b == 0x61) {
        // skip length, then resultCode 0x0a 0x01 <code>
        let mut i = pos + 1;
        if resp[i] & 0x80 != 0 { i += 1 + (resp[i] & 0x7f) as usize; } else { i += 1; }
        if i + 2 < n && resp[i] == 0x0a && resp[i+2] == 0 {
            let default_role = state.setting("ldap_default_role").and_then(|v| v.as_str().map(|s| s.to_string())).unwrap_or_else(|| "viewer".into());
            return Ok(default_role);
        }
    }
    Err("ldap bind failed".into())
}
async fn logout(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Ok(authed) = authenticate(&state, &headers) {
        let cookie = headers.get("cookie").and_then(|v| v.to_str().ok()).unwrap_or("");
        let sid = cookie.split(';').filter_map(|p| p.trim().strip_prefix("rf_session=")).next().unwrap_or("");
        { let db = state.db.lock();
          let _ = db.execute("DELETE FROM sessions WHERE id=?1", params![sid]); }
        state.audit(&authed.user.username, "auth.logout", "", &json!({}));
    }
    ([(header::SET_COOKIE, "rf_session=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0".to_string())], Json(json!({"ok":true}))).into_response()
}
async fn me(State(state): State<AppState>, headers: HeaderMap) -> Response {
    match authenticate(&state, &headers) {
        Ok(a) => ok(json!({"user":a.user.to_json(),"csrf_token":a.csrf})),
        Err(r) => r,
    }
}
async fn totp_setup(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "read", None) { Ok(a)=>a, Err(r)=>return r };
    let mut secret_bytes = [0u8;20]; rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut secret_bytes);
    let secret = base32_encode(&secret_bytes);
    let recovery: Vec<String> = (0..8).map(|_| token()[3..11].to_string()).collect();
    let recovery_hashes: Vec<String> = recovery.iter().map(|c| sha256hex(c.as_bytes())).collect();
    { let db = state.db.lock();
      let _ = db.execute("UPDATE users SET totp_secret=?1,recovery_codes=?2 WHERE id=?3",
          params![encrypt(&state.master_key, &secret), serde_json::to_string(&recovery_hashes).unwrap(), authed.user.id]); }
    ok(json!({"secret":secret,"otpauth_url":format!("otpauth://totp/RunForge:{}?secret={}&issuer=RunForge", authed.user.username, secret),"recovery_codes":recovery}))
}
async fn totp_enable(State(state): State<AppState>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "read", None) { Ok(a)=>a, Err(r)=>return r };
    let secret = { let db = state.db.lock();
        db.query_row("SELECT totp_secret FROM users WHERE id=?1", params![authed.user.id], |r| r.get::<_,Option<String>>(0)).ok().flatten().unwrap_or_default() };
    let plain = if is_encrypted(&secret) { decrypt(&state.master_key, &secret).unwrap_or_default() } else { secret };
    if !totp_verify(&plain, body["code"].as_str().unwrap_or("")) { return err(StatusCode::BAD_REQUEST, "invalid TOTP code"); }
    { let db = state.db.lock();
      let _ = db.execute("UPDATE users SET totp_enabled=1 WHERE id=?1", params![authed.user.id]); }
    state.audit(&authed.user.username, "auth.totp_enable", "", &json!({}));
    ok(json!({"ok":true}))
}
async fn oidc_login(State(state): State<AppState>) -> Response {
    let issuer = state.setting("oidc_issuer").and_then(|v| v.as_str().map(|s| s.to_string())).unwrap_or_default();
    let client_id = state.setting("oidc_client_id").and_then(|v| v.as_str().map(|s| s.to_string())).unwrap_or_default();
    let redirect = state.setting("oidc_redirect_uri").and_then(|v| v.as_str().map(|s| s.to_string())).unwrap_or_default();
    if issuer.is_empty() { return err(StatusCode::NOT_IMPLEMENTED, "OIDC not configured (settings oidc_issuer/oidc_client_id/oidc_redirect_uri)"); }
    let allow_private = state.setting_bool("allow_private_urls", false);
    let discovery = match http_get(&format!("{issuer}/.well-known/openid-configuration"), &[], allow_private) {
        Ok((200, body)) => serde_json::from_str::<Value>(&body).unwrap_or(json!({})),
        _ => return err(StatusCode::BAD_GATEWAY, "OIDC discovery failed"),
    };
    let auth_endpoint = discovery["authorization_endpoint"].as_str().unwrap_or("");
    let st = token(); let nonce = token(); let verifier = token();
    let challenge = {
        use base64::Engine;
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sha2::Sha256::digest(verifier.as_bytes()))
    };
    { let db = state.db.lock();
      let _ = db.execute("INSERT INTO oidc_states(state,nonce,verifier,expires) VALUES(?1,?2,?3,?4)", params![st, nonce, verifier, now()+600]); }
    let url = format!("{}?response_type=code&client_id={}&redirect_uri={}&scope=openid%20profile%20email&state={}&nonce={}&code_challenge={}&code_challenge_method=S256",
        auth_endpoint, integrations::urlencode(&client_id), integrations::urlencode(&redirect), st, nonce, challenge);
    ([(header::LOCATION, url)], StatusCode::FOUND).into_response()
}
async fn oidc_callback(State(state): State<AppState>, Query(q): Query<HashMap<String,String>>) -> Response {
    let code = q.get("code").cloned().unwrap_or_default();
    let st = q.get("state").cloned().unwrap_or_default();
    let (nonce, verifier) = { let db = state.db.lock();
        let row = db.query_row("SELECT nonce,verifier,expires FROM oidc_states WHERE state=?1", params![st],
            |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)?))).ok();
        let _ = db.execute("DELETE FROM oidc_states WHERE state=?1", params![st]);
        match row { Some((n,v,exp)) if exp > now() => (n,v), _ => return err(StatusCode::BAD_REQUEST, "invalid/expired OIDC state") }
    };
    let _ = nonce;
    let issuer = state.setting("oidc_issuer").and_then(|v| v.as_str().map(|s| s.to_string())).unwrap_or_default();
    let client_id = state.setting("oidc_client_id").and_then(|v| v.as_str().map(|s| s.to_string())).unwrap_or_default();
    let client_secret = state.setting("oidc_client_secret").and_then(|v| v.as_str().map(|s| {
        if is_encrypted(s) { decrypt(&state.master_key, s).unwrap_or_default() } else { s.to_string() } })).unwrap_or_default();
    let redirect = state.setting("oidc_redirect_uri").and_then(|v| v.as_str().map(|s| s.to_string())).unwrap_or_default();
    let allow_private = state.setting_bool("allow_private_urls", false);
    let discovery = match http_get(&format!("{issuer}/.well-known/openid-configuration"), &[], allow_private) {
        Ok((200, body)) => serde_json::from_str::<Value>(&body).unwrap_or(json!({})),
        _ => return err(StatusCode::BAD_GATEWAY, "OIDC discovery failed"),
    };
    let token_endpoint = discovery["token_endpoint"].as_str().unwrap_or("").to_string();
    let userinfo_endpoint = discovery["userinfo_endpoint"].as_str().unwrap_or("").to_string();
    let form = format!("grant_type=authorization_code&code={}&redirect_uri={}&client_id={}&client_secret={}&code_verifier={}",
        integrations::urlencode(&code), integrations::urlencode(&redirect), integrations::urlencode(&client_id),
        integrations::urlencode(&client_secret), integrations::urlencode(&verifier));
    let (status, body) = match http_send("POST", &token_endpoint, &[("Content-Type".into(),"application/x-www-form-urlencoded".into())], Some(&form), allow_private) {
        Ok(v) => v, Err(e) => return err(StatusCode::BAD_GATEWAY, &e),
    };
    if status != 200 { return err(StatusCode::BAD_GATEWAY, "OIDC token exchange failed"); }
    let tokens: Value = serde_json::from_str(&body).unwrap_or(json!({}));
    let access = tokens["access_token"].as_str().unwrap_or("");
    let (status, body) = match http_get(&userinfo_endpoint, &[("Authorization".into(), format!("Bearer {access}"))], allow_private) {
        Ok(v) => v, Err(e) => return err(StatusCode::BAD_GATEWAY, &e),
    };
    if status != 200 { return err(StatusCode::BAD_GATEWAY, "OIDC userinfo failed"); }
    let info: Value = serde_json::from_str(&body).unwrap_or(json!({}));
    let username = info["preferred_username"].as_str().or_else(|| info["email"].as_str()).or_else(|| info["sub"].as_str()).unwrap_or("oidc-user").to_string();
    let groups = info["groups"].as_array().map(|a| a.iter().filter_map(|g| g.as_str()).collect::<Vec<_>>().join(",")).unwrap_or_default();
    let role = map_groups_to_role(&state, &groups);
    let uid = { let db = state.db.lock();
        db.query_row("SELECT id FROM users WHERE username=?1", params![username], |r| r.get::<_,String>(0))
            .unwrap_or_else(|_| { let uid = id();
                let _ = db.execute("INSERT INTO users(id,username,password_hash,role,created) VALUES(?1,?2,'',?3,?4)", params![uid, username, role, now()]);
                uid }) };
    let (sid, _csrf) = create_session(&state, &uid);
    state.audit(&username, "auth.oidc_login", "", &json!({"role":role}));
    ([(header::SET_COOKIE, session_cookie(&sid)), (header::LOCATION, "/".to_string())], StatusCode::FOUND).into_response()
}
use sha2::Digest as _;
async fn oauth_token(State(state): State<AppState>, body: String) -> Response {
    // client_credentials grant, form-encoded
    let params_map: HashMap<String,String> = body.split('&').filter_map(|p| p.split_once('='))
        .map(|(k,v)| (k.to_string(), v.replace('+'," "))).collect();
    if params_map.get("grant_type").map(|s| s.as_str()) != Some("client_credentials") {
        return err(StatusCode::BAD_REQUEST, "only client_credentials supported");
    }
    let client_id = params_map.get("client_id").cloned().unwrap_or_default();
    let client_secret = params_map.get("client_secret").cloned().unwrap_or_default();
    let row = { let db = state.db.lock();
        db.query_row("SELECT client_secret_hash,user_id,scopes FROM oauth_apps WHERE client_id=?1", params![client_id],
            |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?))).ok() };
    let (hash, user_id, scopes) = match row { Some(v)=>v, None=>return err(StatusCode::UNAUTHORIZED,"invalid client") };
    if !ct_eq(&hash, &sha256hex(client_secret.as_bytes())) { return err(StatusCode::UNAUTHORIZED, "invalid client secret"); }
    let tok = token();
    { let db = state.db.lock();
      let _ = db.execute("INSERT INTO api_tokens(id,user_id,name,token_hash,scopes,expires,created) VALUES(?1,?2,'oauth',?3,?4,?5,?6)",
          params![id(), user_id, sha256hex(tok.as_bytes()), scopes, now()+3600, now()]); }
    ok(json!({"access_token":tok,"token_type":"Bearer","expires_in":3600}))
}
async fn list_oauth_apps(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "*", None) { return r; }
    let db = state.db.lock();
    let mut stmt = db.prepare("SELECT id,name,client_id,scopes,created FROM oauth_apps").unwrap();
    let rows: Vec<Value> = stmt.query_map([], |r| Ok(json!({"id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?,"client_id":r.get::<_,String>(2)?,"scopes":serde_json::from_str::<Value>(&r.get::<_,String>(3)?).unwrap_or(json!([])),"created":r.get::<_,i64>(4)?})))
        .map(|rows| rows.flatten().collect()).unwrap_or_default();
    ok(json!({"apps":rows}))
}
async fn create_oauth_app(State(state): State<AppState>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "*", None) { Ok(a)=>a, Err(r)=>return r };
    let client_id = format!("rfapp_{}", &id()[..16]); let secret = token();
    { let db = state.db.lock();
      let _ = db.execute("INSERT INTO oauth_apps(id,name,client_id,client_secret_hash,scopes,user_id,created) VALUES(?1,?2,?3,?4,?5,?6,?7)",
          params![id(), body["name"].as_str().unwrap_or("app"), client_id, sha256hex(secret.as_bytes()),
                  body.get("scopes").cloned().unwrap_or(json!([])).to_string(), authed.user.id, now()]); }
    state.audit(&authed.user.username, "oauth_app.create", &client_id, &json!({}));
    ok(json!({"client_id":client_id,"client_secret":secret}))
}

// ---------- Users / roles / tokens ----------
async fn list_users(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "*", None) { return r; }
    let db = state.db.lock();
    let mut stmt = db.prepare("SELECT id,username,role,totp_enabled,must_change,created FROM users ORDER BY username").unwrap();
    let rows: Vec<Value> = stmt.query_map([], |r| Ok(json!({"id":r.get::<_,String>(0)?,"username":r.get::<_,String>(1)?,"role":r.get::<_,String>(2)?,"totp_enabled":r.get::<_,i64>(3)?!=0,"must_change_password":r.get::<_,i64>(4)?!=0,"created":r.get::<_,i64>(5)?})))
        .map(|rows| rows.flatten().collect()).unwrap_or_default();
    ok(json!({"users":rows}))
}
async fn create_user(State(state): State<AppState>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "*", None) { Ok(a)=>a, Err(r)=>return r };
    let username = body["username"].as_str().unwrap_or("");
    let password = body["password"].as_str().unwrap_or("");
    if username.is_empty() || password.len() < 8 { return err(StatusCode::BAD_REQUEST, "username + password (>=8) required"); }
    let uid = id();
    let db = state.db.lock();
    match db.execute("INSERT INTO users(id,username,password_hash,role,created) VALUES(?1,?2,?3,?4,?5)",
        params![uid, username, hash_password(password), body["role"].as_str().unwrap_or("viewer"), now()]) {
        Ok(_) => { drop(db); state.audit(&authed.user.username,"user.create",&format!("user:{username}"),&json!({"role":body["role"]}));
                   ok(json!({"id":uid,"username":username,"role":body["role"].as_str().unwrap_or("viewer")})) }
        Err(e) => err(StatusCode::CONFLICT, &e.to_string()),
    }
}
async fn update_user(State(state): State<AppState>, headers: HeaderMap, Path(uid): Path<String>, Json(body): Json<Value>) -> Response {
    let authed = match require(&state, &headers, &Method::PUT, "*", None) { Ok(a)=>a, Err(r)=>return r };
    let db = state.db.lock();
    if let Some(role) = body["role"].as_str() { let _ = db.execute("UPDATE users SET role=?1 WHERE id=?2", params![role, uid]); }
    if let Some(pw) = body["password"].as_str() {
        if pw.len() < 8 { return err(StatusCode::BAD_REQUEST, "password >=8"); }
        let _ = db.execute("UPDATE users SET password_hash=?1,must_change=0 WHERE id=?2", params![hash_password(pw), uid]);
    }
    drop(db); state.audit(&authed.user.username,"user.update",&format!("user:{uid}"),&json!({}));
    ok(json!({"ok":true}))
}
async fn delete_user(State(state): State<AppState>, headers: HeaderMap, Path(uid): Path<String>) -> Response {
    let authed = match require(&state, &headers, &Method::DELETE, "*", None) { Ok(a)=>a, Err(r)=>return r };
    let db = state.db.lock();
    let _ = db.execute("DELETE FROM sessions WHERE user_id=?1", params![uid]);
    let _ = db.execute("DELETE FROM users WHERE id=?1", params![uid]);
    drop(db); state.audit(&authed.user.username,"user.delete",&format!("user:{uid}"),&json!({}));
    ok(json!({"ok":true}))
}
async fn list_roles(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "read", None) { return r; }
    let db = state.db.lock();
    let mut stmt = db.prepare("SELECT id,name,permissions FROM roles ORDER BY name").unwrap();
    let mut rows: Vec<Value> = stmt.query_map([], |r| Ok(json!({"id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?,"permissions":serde_json::from_str::<Value>(&r.get::<_,String>(2)?).unwrap_or(json!([])),"builtin":false})))
        .map(|rows| rows.flatten().collect()).unwrap_or_default();
    for (name, perms) in [("admin",vec!["*"]),("operator",vec!["read","write","run"]),("approver",vec!["read","approve"]),("viewer",vec!["read"])] {
        rows.push(json!({"id":name,"name":name,"permissions":perms,"builtin":true}));
    }
    ok(json!({"roles":rows,"all_permissions":["read","write","run","approve","*"]}))
}
async fn create_role(State(state): State<AppState>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "*", None) { Ok(a)=>a, Err(r)=>return r };
    let name = body["name"].as_str().unwrap_or("");
    if name.is_empty() || builtin_perms(name).is_some() { return err(StatusCode::BAD_REQUEST, "invalid/reserved role name"); }
    let rid = id();
    let db = state.db.lock();
    match db.execute("INSERT INTO roles(id,name,permissions,created) VALUES(?1,?2,?3,?4)",
        params![rid, name, body.get("permissions").cloned().unwrap_or(json!(["read"])).to_string(), now()]) {
        Ok(_) => { drop(db); state.audit(&authed.user.username,"role.create",&format!("role:{name}"),&json!({})); ok(json!({"id":rid,"name":name})) }
        Err(e) => err(StatusCode::CONFLICT, &e.to_string()),
    }
}
async fn update_role(State(state): State<AppState>, headers: HeaderMap, Path(rid): Path<String>, Json(body): Json<Value>) -> Response {
    let authed = match require(&state, &headers, &Method::PUT, "*", None) { Ok(a)=>a, Err(r)=>return r };
    let db = state.db.lock();
    let _ = db.execute("UPDATE roles SET permissions=?1 WHERE id=?2", params![body.get("permissions").cloned().unwrap_or(json!([])).to_string(), rid]);
    drop(db); state.audit(&authed.user.username,"role.update",&format!("role:{rid}"),&json!({}));
    ok(json!({"ok":true}))
}
async fn delete_role(State(state): State<AppState>, headers: HeaderMap, Path(rid): Path<String>) -> Response {
    let authed = match require(&state, &headers, &Method::DELETE, "*", None) { Ok(a)=>a, Err(r)=>return r };
    let db = state.db.lock();
    let _ = db.execute("DELETE FROM roles WHERE id=?1", params![rid]);
    drop(db); state.audit(&authed.user.username,"role.delete",&format!("role:{rid}"),&json!({}));
    ok(json!({"ok":true}))
}
async fn list_tokens(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let authed = match require(&state, &headers, &Method::GET, "read", None) { Ok(a)=>a, Err(r)=>return r };
    let db = state.db.lock();
    let mut stmt = db.prepare("SELECT id,name,scopes,expires,created FROM api_tokens WHERE user_id=?1").unwrap();
    let rows: Vec<Value> = stmt.query_map(params![authed.user.id], |r| Ok(json!({"id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?,"scopes":serde_json::from_str::<Value>(&r.get::<_,String>(2)?).unwrap_or(json!([])),"expires":r.get::<_,i64>(3)?,"created":r.get::<_,i64>(4)?})))
        .map(|rows| rows.flatten().collect()).unwrap_or_default();
    ok(json!({"tokens":rows}))
}
async fn create_token(State(state): State<AppState>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "read", None) { Ok(a)=>a, Err(r)=>return r };
    let tok = token(); let tid = id();
    let expires = body.get("expires_in_days").and_then(|v| v.as_i64()).map(|d| now()+d*86400).unwrap_or(0);
    { let db = state.db.lock();
      let _ = db.execute("INSERT INTO api_tokens(id,user_id,name,token_hash,scopes,expires,created) VALUES(?1,?2,?3,?4,?5,?6,?7)",
          params![tid, authed.user.id, body["name"].as_str().unwrap_or("token"), sha256hex(tok.as_bytes()),
                  body.get("scopes").cloned().unwrap_or(json!([])).to_string(), expires, now()]); }
    state.audit(&authed.user.username,"token.create",&format!("token:{tid}"),&json!({}));
    ok(json!({"id":tid,"token":tok}))
}
async fn delete_token(State(state): State<AppState>, headers: HeaderMap, Path(tid): Path<String>) -> Response {
    let authed = match require(&state, &headers, &Method::DELETE, "read", None) { Ok(a)=>a, Err(r)=>return r };
    let db = state.db.lock();
    let _ = db.execute("DELETE FROM api_tokens WHERE id=?1 AND user_id=?2", params![tid, authed.user.id]);
    drop(db); state.audit(&authed.user.username,"token.delete",&format!("token:{tid}"),&json!({}));
    ok(json!({"ok":true}))
}

// ---------- Projects ----------
fn project_json(db: &rusqlite::Connection, pid: &str) -> Option<Value> {
    db.query_row("SELECT id,name,data_json,created,updated FROM projects WHERE id=?1", params![pid],
        |r| Ok(json!({"id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?,
            "data":serde_json::from_str::<Value>(&r.get::<_,String>(2)?).unwrap_or(json!({})),
            "created":r.get::<_,i64>(3)?,"updated":r.get::<_,i64>(4)?}))).ok()
}
async fn list_projects(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "read", None) { return r; }
    let db = state.db.lock();
    let mut stmt = db.prepare("SELECT id FROM projects ORDER BY created").unwrap();
    let ids: Vec<String> = stmt.query_map([], |r| r.get(0)).map(|rows| rows.flatten().collect()).unwrap_or_default();
    let projects: Vec<Value> = ids.iter().filter_map(|pid| project_json(&db, pid)).collect();
    ok(json!({"projects":projects}))
}
async fn create_project(State(state): State<AppState>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "write", None) { Ok(a)=>a, Err(r)=>return r };
    let name = body["name"].as_str().unwrap_or("");
    if name.is_empty() { return err(StatusCode::BAD_REQUEST, "name required"); }
    let pid = id();
    { let db = state.db.lock();
      let _ = db.execute("INSERT INTO projects(id,name,data_json,created,updated) VALUES(?1,?2,?3,?4,?4)",
          params![pid, name, body.get("data").cloned().unwrap_or(json!({})).to_string(), now()]);
      let _ = db.execute("INSERT OR IGNORE INTO project_members(project_id,user_id,role) VALUES(?1,?2,'admin')", params![pid, authed.user.id]); }
    std::fs::create_dir_all(state.project_dir(&pid)).ok();
    state.audit(&authed.user.username,"project.create",&format!("project:{pid}"),&json!({"name":name}));
    let db = state.db.lock();
    ok(project_json(&db, &pid).unwrap())
}
async fn get_project(State(state): State<AppState>, headers: HeaderMap, Path(pid): Path<String>) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "read", Some(&pid)) { return r; }
    let db = state.db.lock();
    match project_json(&db, &pid) { Some(p)=>ok(p), None=>err(StatusCode::NOT_FOUND,"project not found") }
}
async fn update_project(State(state): State<AppState>, headers: HeaderMap, Path(pid): Path<String>, Json(body): Json<Value>) -> Response {
    let authed = match require(&state, &headers, &Method::PUT, "write", Some(&pid)) { Ok(a)=>a, Err(r)=>return r };
    let db = state.db.lock();
    if let Some(name) = body["name"].as_str() { let _ = db.execute("UPDATE projects SET name=?1,updated=?2 WHERE id=?3", params![name, now(), pid]); }
    if let Some(data) = body.get("data") { let _ = db.execute("UPDATE projects SET data_json=?1,updated=?2 WHERE id=?3", params![data.to_string(), now(), pid]); }
    drop(db); state.audit(&authed.user.username,"project.update",&format!("project:{pid}"),&json!({}));
    let db = state.db.lock();
    match project_json(&db, &pid) { Some(p)=>ok(p), None=>err(StatusCode::NOT_FOUND,"project not found") }
}
async fn delete_project(State(state): State<AppState>, headers: HeaderMap, Path(pid): Path<String>) -> Response {
    let authed = match require(&state, &headers, &Method::DELETE, "*", Some(&pid)) { Ok(a)=>a, Err(r)=>return r };
    { let db = state.db.lock();
      let _ = db.execute("DELETE FROM entities WHERE project_id=?1", params![pid]);
      let _ = db.execute("DELETE FROM project_members WHERE project_id=?1", params![pid]);
      let _ = db.execute("DELETE FROM projects WHERE id=?1", params![pid]); }
    state.audit(&authed.user.username,"project.delete",&format!("project:{pid}"),&json!({}));
    ok(json!({"ok":true}))
}
async fn list_members(State(state): State<AppState>, headers: HeaderMap, Path(pid): Path<String>) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "read", Some(&pid)) { return r; }
    let db = state.db.lock();
    let mut stmt = db.prepare("SELECT u.id,u.username,m.role FROM project_members m JOIN users u ON u.id=m.user_id WHERE m.project_id=?1").unwrap();
    let rows: Vec<Value> = stmt.query_map(params![pid], |r| Ok(json!({"user_id":r.get::<_,String>(0)?,"username":r.get::<_,String>(1)?,"role":r.get::<_,String>(2)?})))
        .map(|rows| rows.flatten().collect()).unwrap_or_default();
    ok(json!({"members":rows}))
}
async fn add_member(State(state): State<AppState>, headers: HeaderMap, Path(pid): Path<String>, Json(body): Json<Value>) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "*", Some(&pid)) { Ok(a)=>a, Err(r)=>return r };
    let db = state.db.lock();
    let uid: Option<String> = body["user_id"].as_str().map(|s| s.to_string())
        .or_else(|| body["username"].as_str().and_then(|u| db.query_row("SELECT id FROM users WHERE username=?1", params![u], |r| r.get(0)).ok()));
    let uid = match uid { Some(u)=>u, None=>return err(StatusCode::BAD_REQUEST,"user not found") };
    let _ = db.execute("INSERT INTO project_members(project_id,user_id,role) VALUES(?1,?2,?3) ON CONFLICT(project_id,user_id) DO UPDATE SET role=?3",
        params![pid, uid, body["role"].as_str().unwrap_or("viewer")]);
    drop(db); state.audit(&authed.user.username,"project.member",&format!("project:{pid}"),&json!({"user_id":uid}));
    ok(json!({"ok":true}))
}
async fn export_project(State(state): State<AppState>, headers: HeaderMap, Path(pid): Path<String>, Query(q): Query<HashMap<String,String>>) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "read", Some(&pid)) { return r; }
    let db = state.db.lock();
    let project = match project_json(&db, &pid) { Some(p)=>p, None=>return err(StatusCode::NOT_FOUND,"project not found") };
    let mut entities = Vec::new();
    let mut stmt = db.prepare("SELECT id,kind,name,data_json FROM entities WHERE project_id=?1 ORDER BY kind,name").unwrap();
    let rows: Vec<(String,String,String,String)> = stmt.query_map(params![pid], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))
        .map(|rows| rows.flatten().collect()).unwrap_or_default();
    for (eid, kind, name, data) in rows {
        let data: Value = serde_json::from_str(&data).unwrap_or(json!({}));
        entities.push(json!({"id":eid,"kind":kind,"name":name,"data":mask_entity_data(&kind,&data)}));
    }
    let export = json!({"runforge_export":1,"project":project,"entities":entities,"note":"secrets exported by name only (masked)"});
    if q.get("format").map(|s| s.as_str()) == Some("yaml") {
        // JSON is valid YAML 1.2; emit pretty JSON with yaml content type
        return ([(header::CONTENT_TYPE,"application/yaml")], serde_json::to_string_pretty(&export).unwrap()).into_response();
    }
    ok(export)
}
async fn import_project(State(state): State<AppState>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "write", None) { Ok(a)=>a, Err(r)=>return r };
    let name = body["project"]["name"].as_str().unwrap_or("imported");
    let pid = id();
    { let db = state.db.lock();
      let _ = db.execute("INSERT INTO projects(id,name,data_json,created,updated) VALUES(?1,?2,?3,?4,?4)",
          params![pid, name, body["project"].get("data").cloned().unwrap_or(json!({})).to_string(), now()]);
      let _ = db.execute("INSERT OR IGNORE INTO project_members(project_id,user_id,role) VALUES(?1,?2,'admin')", params![pid, authed.user.id]);
      if let Some(entities) = body["entities"].as_array() {
          for e in entities {
              let _ = db.execute("INSERT INTO entities(id,project_id,kind,name,data_json,created,updated) VALUES(?1,?2,?3,?4,?5,?6,?6)",
                  params![id(), pid, e["kind"].as_str().unwrap_or("template"), e["name"].as_str().unwrap_or(""),
                          encrypt_entity_data(&state.master_key, &e.get("data").cloned().unwrap_or(json!({}))).to_string(), now()]);
          }
      } }
    std::fs::create_dir_all(state.project_dir(&pid)).ok();
    state.audit(&authed.user.username,"project.import",&format!("project:{pid}"),&json!({"name":name}));
    ok(json!({"id":pid,"name":name}))
}

// ---------- Generic entities ----------
fn validate_entity(kind: &str, data: &Value) -> Result<(),String> {
    match kind {
        "schedule" => { let cron = data["cron"].as_str().unwrap_or("");
            if !cron_valid(cron) { return Err(format!("invalid cron expression: {cron}")); } }
        "template" => { let t = data["type"].as_str().unwrap_or("shell");
            if !["ansible","terraform","tofu","shell","python","powershell","steps","adhoc"].contains(&t) {
                return Err(format!("unknown template type {t}")); }
            if t=="steps" && !data["steps"].is_array() { return Err("steps template needs steps[]".into()); } }
        "workflow" => validate_workflow(data)?,
        _ => {}
    }
    Ok(())
}
async fn list_entities(State(state): State<AppState>, headers: HeaderMap, Path((pid, kind_path)): Path<(String,String)>) -> Response {
    let kind = match kind_of(&kind_path) { Some(k)=>k, None=>return err(StatusCode::NOT_FOUND,"unknown kind") };
    if let Err(r) = require(&state, &headers, &Method::GET, "read", Some(&pid)) { return r; }
    let db = state.db.lock();
    let mut stmt = db.prepare("SELECT id,name,data_json,created,updated FROM entities WHERE project_id=?1 AND kind=?2 ORDER BY name").unwrap();
    let rows: Vec<Value> = stmt.query_map(params![pid, kind], |r| {
        let data: Value = serde_json::from_str(&r.get::<_,String>(2)?).unwrap_or(json!({}));
        Ok(entity_json(&r.get::<_,String>(0)?, &pid, kind, &r.get::<_,String>(1)?, mask_entity_data(kind,&data), r.get(3)?, r.get(4)?))
    }).map(|rows| rows.flatten().collect()).unwrap_or_default();
    ok(json!({kind_path: rows}))
}
async fn create_entity(State(state): State<AppState>, headers: HeaderMap, Path((pid, kind_path)): Path<(String,String)>, Json(body): Json<Value>) -> Response {
    let kind = match kind_of(&kind_path) { Some(k)=>k, None=>return err(StatusCode::NOT_FOUND,"unknown kind") };
    let authed = match require(&state, &headers, &Method::POST, "write", Some(&pid)) { Ok(a)=>a, Err(r)=>return r };
    let name = body["name"].as_str().unwrap_or("");
    if name.is_empty() { return err(StatusCode::BAD_REQUEST, "name required"); }
    let mut data = body.get("data").cloned().unwrap_or(json!({}));
    if let Err(e) = validate_entity(kind, &data) { return err(StatusCode::BAD_REQUEST, &e); }
    let mut enrollment_token = None;
    if kind == "runner" {
        let tok = token();
        data["enrollment_token_hash"] = json!(sha256hex(tok.as_bytes()));
        data["status"] = json!("pending");
        enrollment_token = Some(tok);
    }
    if kind == "workflow" && data.get("version").is_none() { data["version"] = json!(1); }
    let eid = id();
    { let db = state.db.lock();
      if db.query_row("SELECT id FROM projects WHERE id=?1", params![pid], |r| r.get::<_,String>(0)).is_err() {
          return err(StatusCode::NOT_FOUND, "project not found");
      }
      let _ = db.execute("INSERT INTO entities(id,project_id,kind,name,data_json,created,updated) VALUES(?1,?2,?3,?4,?5,?6,?6)",
          params![eid, pid, kind, name, encrypt_entity_data(&state.master_key, &data).to_string(), now()]); }
    state.audit(&authed.user.username, &format!("{kind}.create"), &format!("{kind}:{eid}"), &json!({"project_id":pid,"name":name}));
    let mut resp = entity_json(&eid, &pid, kind, name, mask_entity_data(kind,&data), now(), now());
    if let Some(tok) = enrollment_token { resp["data"]["enrollment_token"] = json!(tok); }
    ok(resp)
}
async fn get_entity_h(State(state): State<AppState>, headers: HeaderMap, Path((pid, kind_path, eid)): Path<(String,String,String)>) -> Response {
    let kind = match kind_of(&kind_path) { Some(k)=>k, None=>return err(StatusCode::NOT_FOUND,"unknown kind") };
    if let Err(r) = require(&state, &headers, &Method::GET, "read", Some(&pid)) { return r; }
    let db = state.db.lock();
    match get_entity(&db, &pid, kind, &eid) {
        Some((name, data)) => ok(entity_json(&eid, &pid, kind, &name, mask_entity_data(kind,&data), 0, 0)),
        None => err(StatusCode::NOT_FOUND, "not found"),
    }
}
async fn update_entity(State(state): State<AppState>, headers: HeaderMap, Path((pid, kind_path, eid)): Path<(String,String,String)>, Json(body): Json<Value>) -> Response {
    let kind = match kind_of(&kind_path) { Some(k)=>k, None=>return err(StatusCode::NOT_FOUND,"unknown kind") };
    let authed = match require(&state, &headers, &Method::PUT, "write", Some(&pid)) { Ok(a)=>a, Err(r)=>return r };
    let db = state.db.lock();
    let (old_name, old_data) = match get_entity(&db, &pid, kind, &eid) { Some(v)=>v, None=>return err(StatusCode::NOT_FOUND,"not found") };
    let name = body["name"].as_str().unwrap_or(&old_name).to_string();
    let mut data = body.get("data").cloned().unwrap_or(old_data.clone());
    // preserve masked secrets: "***" means keep old encrypted value
    fn preserve(new: &mut Value, old: &Value) {
        match (new, old) {
            (Value::Object(n), Value::Object(o)) => { for (k,v) in n.iter_mut() {
                if v.as_str() == Some("***") { if let Some(ov) = o.get(k) { *v = ov.clone(); } }
                else if let Some(ov) = o.get(k) { preserve(v, ov); } } }
            _ => {}
        }
    }
    preserve(&mut data, &old_data);
    if kind == "workflow" {
        let v = old_data.get("version").and_then(|x| x.as_i64()).unwrap_or(1);
        data["version"] = json!(v+1);
    }
    if let Err(e) = validate_entity(kind, &data) { return err(StatusCode::BAD_REQUEST, &e); }
    let _ = db.execute("UPDATE entities SET name=?1,data_json=?2,updated=?3 WHERE id=?4 AND project_id=?5 AND kind=?6",
        params![name, encrypt_entity_data(&state.master_key, &data).to_string(), now(), eid, pid, kind]);
    drop(db);
    state.audit(&authed.user.username, &format!("{kind}.update"), &format!("{kind}:{eid}"), &json!({"project_id":pid}));
    ok(entity_json(&eid, &pid, kind, &name, mask_entity_data(kind,&data), 0, now()))
}
async fn delete_entity(State(state): State<AppState>, headers: HeaderMap, Path((pid, kind_path, eid)): Path<(String,String,String)>) -> Response {
    let kind = match kind_of(&kind_path) { Some(k)=>k, None=>return err(StatusCode::NOT_FOUND,"unknown kind") };
    let authed = match require(&state, &headers, &Method::DELETE, "write", Some(&pid)) { Ok(a)=>a, Err(r)=>return r };
    let db = state.db.lock();
    let _ = db.execute("DELETE FROM entities WHERE id=?1 AND project_id=?2 AND kind=?3", params![eid, pid, kind]);
    drop(db);
    state.audit(&authed.user.username, &format!("{kind}.delete"), &format!("{kind}:{eid}"), &json!({"project_id":pid}));
    ok(json!({"ok":true}))
}

// ---------- Run actions ----------
async fn run_template(State(state): State<AppState>, headers: HeaderMap, Path((pid, tid)): Path<(String,String)>, Json(body): Json<Value>) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "run", Some(&pid)) { Ok(a)=>a, Err(r)=>return r };
    match create_run(&state, &pid, Some(&tid), None, body.get("inputs").cloned().unwrap_or(json!({})),
                     &authed.user.username, "", body.get("idempotency_key").and_then(|v| v.as_str())) {
        Ok(run) => ok(run), Err(e) => err(StatusCode::BAD_REQUEST, &e),
    }
}
async fn run_workflow(State(state): State<AppState>, headers: HeaderMap, Path((pid, wid)): Path<(String,String)>, Json(body): Json<Value>) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "run", Some(&pid)) { Ok(a)=>a, Err(r)=>return r };
    match create_run(&state, &pid, None, Some(&wid), body.get("inputs").cloned().unwrap_or(json!({})),
                     &authed.user.username, "", body.get("idempotency_key").and_then(|v| v.as_str())) {
        Ok(run) => ok(run), Err(e) => err(StatusCode::BAD_REQUEST, &e),
    }
}
async fn schedule_run_now(State(state): State<AppState>, headers: HeaderMap, Path((pid, sid)): Path<(String,String)>) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "run", Some(&pid)) { Ok(a)=>a, Err(r)=>return r };
    let data = { let db = state.db.lock();
        match get_entity(&db, &pid, "schedule", &sid) { Some((_,d))=>d, None=>return err(StatusCode::NOT_FOUND,"schedule not found") } };
    let _ = authed;
    match fire_schedule(&state, &sid, &pid, &data) { Ok(run)=>ok(run), Err(e)=>err(StatusCode::BAD_REQUEST,&e) }
}
async fn inventory_sync(State(state): State<AppState>, headers: HeaderMap, Path((pid, iid)): Path<(String,String)>) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "write", Some(&pid)) { Ok(a)=>a, Err(r)=>return r };
    let (name, data) = { let db = state.db.lock();
        match get_entity(&db, &pid, "inventory", &iid) { Some(v)=>v, None=>return err(StatusCode::NOT_FOUND,"inventory not found") } };
    let source = data.get("source").and_then(|v| v.as_str()).unwrap_or("static");
    let allow_private = state.setting_bool("allow_private_urls", false);
    let result: Result<Value,String> = (|| {
        match source {
            "url" => {
                let url = data["url"].as_str().ok_or("inventory url required")?;
                let mut hdrs = Vec::new();
                if let Some(auth) = data.get("auth_header").and_then(|v| v.as_str()) {
                    let plain = if is_encrypted(auth) { decrypt(&state.master_key, auth).unwrap_or_default() } else { auth.to_string() };
                    hdrs.push(("Authorization".into(), plain));
                }
                let (status, body) = http_get(url, &hdrs, allow_private)?;
                if status != 200 { return Err(format!("inventory URL HTTP {status}")); }
                serde_json::from_str(&body).map_err(|e| e.to_string())
            }
            "script" => {
                let script = data["script"].as_str().ok_or("inventory script required")?;
                let workdir = state.project_dir(&pid);
                let mut sink = |_:&str,_:&str| {};
                let r = run_process(&["sh".into(),"-c".into(),script.into()], &workdir, &std::env::vars().collect(), 120, &[], &mut sink, &|| false);
                if r.code != 0 { return Err(format!("dynamic inventory script exit {}", r.code)); }
                serde_json::from_str(&r.output).map_err(|e| format!("dynamic inventory JSON: {e}"))
            }
            "smart" | "constructed" => {
                // filter hosts from a base inventory by tag/var expression "key=value" or "tag:x"
                let base_ref = data["base_inventory"].as_str().ok_or("base_inventory required")?;
                let db = state.db.lock();
                let (_, base) = get_entity(&db, &pid, "inventory", base_ref)
                    .or_else(|| find_entity_by_name(&db, &pid, "inventory", base_ref).map(|(_,n,d)|(n,d)))
                    .ok_or("base inventory not found")?;
                drop(db);
                let filter = data["filter"].as_str().unwrap_or("");
                let hosts: Vec<Value> = inventory_hosts(&base).into_iter().filter(|h| {
                    if let Some(tag) = filter.strip_prefix("tag:") {
                        h["tags"].as_array().map(|a| a.iter().any(|t| t.as_str()==Some(tag))).unwrap_or(false)
                    } else if let Some((k,v)) = filter.split_once('=') {
                        h["vars"][k].as_str() == Some(v) || h[k].as_str() == Some(v)
                    } else { true }
                }).collect();
                Ok(json!({"hosts":hosts}))
            }
            _ => Ok(data.clone()),
        }
    })();
    match result {
        Ok(synced) => {
            let mut new_data = data.clone();
            if let Some(hosts) = synced.get("hosts") { new_data["hosts"] = hosts.clone(); }
            if let Some(groups) = synced.get("groups") { new_data["groups"] = groups.clone(); }
            new_data["synced_at"] = json!(now());
            { let db = state.db.lock();
              let _ = db.execute("UPDATE entities SET data_json=?1,updated=?2 WHERE id=?3", params![new_data.to_string(), now(), iid]); }
            state.audit(&authed.user.username,"inventory.sync",&format!("inventory:{iid}"),&json!({"name":name}));
            ok(json!({"ok":true,"hosts":inventory_hosts(&new_data).len(),"synced_at":now()}))
        }
        Err(e) => err(StatusCode::BAD_GATEWAY, &e),
    }
}
async fn host_health(State(state): State<AppState>, headers: HeaderMap, Path((pid, hid)): Path<(String,String)>) -> Response {
    if let Err(r) = require(&state, &headers, &Method::POST, "run", Some(&pid)) { return r; }
    match check_host_health(&state, &hid) { Ok(v)=>ok(v), Err(e)=>err(StatusCode::NOT_FOUND,&e) }
}
async fn secret_sync(State(state): State<AppState>, headers: HeaderMap, Path((pid, sid)): Path<(String,String)>) -> Response {
    if let Err(r) = require(&state, &headers, &Method::POST, "write", Some(&pid)) { return r; }
    match integrations::sync_secret_source(&state, &pid, &sid) { Ok(v)=>ok(v), Err(e)=>err(StatusCode::BAD_GATEWAY,&e) }
}
// Hub: staging -> approve (ed25519 sign) -> verify/download
fn hub_signing_key(state: &AppState) -> ed25519_dalek::SigningKey {
    let path = state.data_dir.join("hub-signing.key");
    if let Ok(content) = std::fs::read_to_string(&path) {
        if let Ok(bytes) = hex::decode(content.trim()) {
            if bytes.len() == 32 { let mut k=[0u8;32]; k.copy_from_slice(&bytes); return ed25519_dalek::SigningKey::from_bytes(&k); }
        }
    }
    let key = ed25519_dalek::SigningKey::generate(&mut rand::rngs::OsRng);
    let _ = write_0600(&path, hex::encode(key.to_bytes()).as_bytes());
    key
}
async fn hub_upload(State(state): State<AppState>, headers: HeaderMap, Path((pid, hid)): Path<(String,String)>, body: Bytes) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "write", Some(&pid)) { Ok(a)=>a, Err(r)=>return r };
    if body.len() > 100_000_000 { return err(StatusCode::PAYLOAD_TOO_LARGE, "hub artifact >100MB"); }
    let path = state.data_dir.join("hub").join(&hid);
    if std::fs::write(&path, &body).is_err() { return err(StatusCode::INTERNAL_SERVER_ERROR, "write failed"); }
    let sha = sha256hex(&body);
    { let db = state.db.lock();
      if let Some((_, mut data)) = get_entity(&db, &pid, "hub_item", &hid) {
          data["sha256"] = json!(sha); data["size"] = json!(body.len()); data["status"] = json!("staging");
          let _ = db.execute("UPDATE entities SET data_json=?1,updated=?2 WHERE id=?3", params![data.to_string(), now(), hid]);
      } }
    state.audit(&authed.user.username,"hub.upload",&format!("hub_item:{hid}"),&json!({"sha256":sha}));
    ok(json!({"ok":true,"sha256":sha,"status":"staging"}))
}
async fn hub_approve(State(state): State<AppState>, headers: HeaderMap, Path((pid, hid)): Path<(String,String)>) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "approve", Some(&pid)) { Ok(a)=>a, Err(r)=>return r };
    use ed25519_dalek::Signer;
    let path = state.data_dir.join("hub").join(&hid);
    let bytes = match std::fs::read(&path) { Ok(b)=>b, Err(_)=>return err(StatusCode::BAD_REQUEST,"no artifact uploaded") };
    let key = hub_signing_key(&state);
    let signature = key.sign(&bytes);
    { let db = state.db.lock();
      if let Some((_, mut data)) = get_entity(&db, &pid, "hub_item", &hid) {
          data["status"] = json!("approved");
          data["signature"] = json!(hex::encode(signature.to_bytes()));
          data["signing_public_key"] = json!(hex::encode(key.verifying_key().to_bytes()));
          data["sha256"] = json!(sha256hex(&bytes));
          let _ = db.execute("UPDATE entities SET data_json=?1,updated=?2 WHERE id=?3", params![data.to_string(), now(), hid]);
      } else { return err(StatusCode::NOT_FOUND,"hub item not found"); } }
    state.audit(&authed.user.username,"hub.approve",&format!("hub_item:{hid}"),&json!({}));
    ok(json!({"ok":true,"status":"approved"}))
}
async fn hub_verify(State(state): State<AppState>, headers: HeaderMap, Path((pid, hid)): Path<(String,String)>) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "read", Some(&pid)) { return r; }
    use ed25519_dalek::Verifier;
    let data = { let db = state.db.lock();
        match get_entity(&db, &pid, "hub_item", &hid) { Some((_,d))=>d, None=>return err(StatusCode::NOT_FOUND,"not found") } };
    let bytes = std::fs::read(state.data_dir.join("hub").join(&hid)).unwrap_or_default();
    let sha_ok = data["sha256"].as_str() == Some(&sha256hex(&bytes));
    let sig_ok = (|| -> Option<bool> {
        let pk = hex::decode(data["signing_public_key"].as_str()?).ok()?;
        let sig = hex::decode(data["signature"].as_str()?).ok()?;
        let vk = ed25519_dalek::VerifyingKey::from_bytes(pk.as_slice().try_into().ok()?).ok()?;
        let signature = ed25519_dalek::Signature::from_bytes(sig.as_slice().try_into().ok()?);
        Some(vk.verify(&bytes, &signature).is_ok())
    })().unwrap_or(false);
    ok(json!({"sha256_ok":sha_ok,"signature_ok":sig_ok,"status":data["status"]}))
}
async fn hub_download(State(state): State<AppState>, headers: HeaderMap, Path((pid, hid)): Path<(String,String)>) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "read", Some(&pid)) { return r; }
    match std::fs::read(state.data_dir.join("hub").join(&hid)) {
        Ok(bytes) => ([(header::CONTENT_TYPE,"application/octet-stream")], bytes).into_response(),
        Err(_) => err(StatusCode::NOT_FOUND, "no artifact"),
    }
}
// Files
async fn list_files(State(state): State<AppState>, headers: HeaderMap, Path(pid): Path<String>) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "read", Some(&pid)) { return r; }
    let base = state.project_dir(&pid);
    let mut files = Vec::new();
    fn walk(base: &std::path::Path, dir: &std::path::Path, out: &mut Vec<Value>) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir() { walk(base, &p, out); }
                else if let Ok(rel) = p.strip_prefix(base) {
                    out.push(json!({"path":rel.to_string_lossy(),"size":e.metadata().map(|m| m.len()).unwrap_or(0)}));
                }
            }
        }
    }
    walk(&base, &base, &mut files);
    ok(json!({"files":files}))
}
async fn read_file(State(state): State<AppState>, headers: HeaderMap, Path(pid): Path<String>, Query(q): Query<HashMap<String,String>>) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "read", Some(&pid)) { return r; }
    let rel = q.get("path").cloned().unwrap_or_default();
    let target = match safe_join(&state.project_dir(&pid), &rel) { Some(t)=>t, None=>return err(StatusCode::BAD_REQUEST,"path traversal denied") };
    match std::fs::read_to_string(&target) {
        Ok(content) => ok(json!({"path":rel,"content":content})),
        Err(_) => err(StatusCode::NOT_FOUND, "file not found"),
    }
}
async fn write_file(State(state): State<AppState>, headers: HeaderMap, Path(pid): Path<String>, Json(body): Json<Value>) -> Response {
    let authed = match require(&state, &headers, &Method::PUT, "write", Some(&pid)) { Ok(a)=>a, Err(r)=>return r };
    let rel = body["path"].as_str().unwrap_or("");
    let target = match safe_join(&state.project_dir(&pid), rel) { Some(t)=>t, None=>return err(StatusCode::BAD_REQUEST,"path traversal denied") };
    if let Some(parent) = target.parent() { std::fs::create_dir_all(parent).ok(); }
    match std::fs::write(&target, body["content"].as_str().unwrap_or("")) {
        Ok(_) => { state.audit(&authed.user.username,"file.write",&format!("project:{pid}"),&json!({"path":rel})); ok(json!({"ok":true})) }
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}
async fn delete_file(State(state): State<AppState>, headers: HeaderMap, Path(pid): Path<String>, Query(q): Query<HashMap<String,String>>) -> Response {
    let authed = match require(&state, &headers, &Method::DELETE, "write", Some(&pid)) { Ok(a)=>a, Err(r)=>return r };
    let rel = q.get("path").cloned().unwrap_or_default();
    let target = match safe_join(&state.project_dir(&pid), &rel) { Some(t)=>t, None=>return err(StatusCode::BAD_REQUEST,"path traversal denied") };
    let _ = std::fs::remove_file(&target);
    state.audit(&authed.user.username,"file.delete",&format!("project:{pid}"),&json!({"path":rel}));
    ok(json!({"ok":true}))
}
async fn upload_zip(State(state): State<AppState>, headers: HeaderMap, Path(pid): Path<String>, body: Bytes) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "write", Some(&pid)) { Ok(a)=>a, Err(r)=>return r };
    if body.len() > 50_000_000 { return err(StatusCode::PAYLOAD_TOO_LARGE, "zip >50MB"); }
    match unzip_to(&body, &state.project_dir(&pid), 200_000_000, 5000) {
        Ok(files) => { state.audit(&authed.user.username,"project.upload_zip",&format!("project:{pid}"),&json!({"files":files.len()}));
                       ok(json!({"ok":true,"files":files})) }
        Err(e) => err(StatusCode::BAD_REQUEST, &e),
    }
}

// ---------- Runs ----------
async fn list_runs(State(state): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String,String>>) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "read", q.get("project_id").map(|s| s.as_str())) { return r; }
    let db = state.db.lock();
    let limit: i64 = q.get("limit").and_then(|v| v.parse().ok()).unwrap_or(100);
    let ids: Vec<String> = if let Some(pid) = q.get("project_id") {
        let mut stmt = db.prepare("SELECT id FROM runs WHERE project_id=?1 ORDER BY created DESC LIMIT ?2").unwrap();
        stmt.query_map(params![pid, limit], |r| r.get(0)).map(|rows| rows.flatten().collect()).unwrap_or_default()
    } else {
        let mut stmt = db.prepare("SELECT id FROM runs ORDER BY created DESC LIMIT ?1").unwrap();
        stmt.query_map(params![limit], |r| r.get(0)).map(|rows| rows.flatten().collect()).unwrap_or_default()
    };
    let runs: Vec<Value> = ids.iter().filter_map(|rid| run_json(&db, rid)).collect();
    ok(json!({"runs":runs}))
}
async fn get_run(State(state): State<AppState>, headers: HeaderMap, Path(rid): Path<String>) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "read", None) { return r; }
    let db = state.db.lock();
    match run_json(&db, &rid) { Some(run)=>ok(run), None=>err(StatusCode::NOT_FOUND,"run not found") }
}
async fn run_logs(State(state): State<AppState>, headers: HeaderMap, Path(rid): Path<String>, Query(q): Query<HashMap<String,String>>) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "read", None) { return r; }
    let after: i64 = q.get("after_seq").and_then(|v| v.parse().ok()).unwrap_or(0);
    let db = state.db.lock();
    let mut stmt = db.prepare("SELECT seq,ts,stream,line FROM run_logs WHERE run_id=?1 AND seq>?2 ORDER BY seq LIMIT 2000").unwrap();
    let logs: Vec<Value> = stmt.query_map(params![rid, after], |r| Ok(json!({"seq":r.get::<_,i64>(0)?,"ts":r.get::<_,i64>(1)?,"stream":r.get::<_,String>(2)?,"line":r.get::<_,String>(3)?})))
        .map(|rows| rows.flatten().collect()).unwrap_or_default();
    ok(json!({"logs":logs}))
}
async fn run_log_txt(State(state): State<AppState>, headers: HeaderMap, Path(rid): Path<String>) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "read", None) { return r; }
    let db = state.db.lock();
    let mut stmt = db.prepare("SELECT line FROM run_logs WHERE run_id=?1 ORDER BY seq").unwrap();
    let lines: Vec<String> = stmt.query_map(params![rid], |r| r.get(0)).map(|rows| rows.flatten().collect()).unwrap_or_default();
    ([(header::CONTENT_TYPE,"text/plain")], lines.join("\n")).into_response()
}
async fn run_cancel(State(state): State<AppState>, headers: HeaderMap, Path(rid): Path<String>) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "run", None) { Ok(a)=>a, Err(r)=>return r };
    let db = state.db.lock();
    let status: String = db.query_row("SELECT status FROM runs WHERE id=?1", params![rid], |r| r.get(0)).unwrap_or_default();
    if status == "queued" {
        let _ = db.execute("UPDATE runs SET status='cancelled',finished=?1 WHERE id=?2", params![now(), rid]);
    } else if status == "running" || status == "waiting_approval" {
        let summary: Value = db.query_row("SELECT summary_json FROM runs WHERE id=?1", params![rid], |r| r.get::<_,String>(0)).ok()
            .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({}));
        let mut summary = summary; summary["cancel_requested"] = json!(true);
        let _ = db.execute("UPDATE runs SET summary_json=?1 WHERE id=?2", params![summary.to_string(), rid]);
    }
    drop(db);
    state.audit(&authed.user.username,"run.cancel",&format!("run:{rid}"),&json!({}));
    ok(json!({"ok":true}))
}
async fn run_relaunch(State(state): State<AppState>, headers: HeaderMap, Path(rid): Path<String>) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "run", None) { Ok(a)=>a, Err(r)=>return r };
    let run = { let db = state.db.lock(); run_json(&db, &rid) };
    let run = match run { Some(r)=>r, None=>return err(StatusCode::NOT_FOUND,"run not found") };
    match create_run(&state, run["project_id"].as_str().unwrap_or(""),
                     run["template_id"].as_str(), run["workflow_id"].as_str(),
                     run["inputs"].clone(), &authed.user.username, "", None) {
        Ok(new_run) => ok(new_run), Err(e) => err(StatusCode::BAD_REQUEST, &e),
    }
}
async fn run_resume(State(state): State<AppState>, headers: HeaderMap, Path(rid): Path<String>) -> Response {
    // Resume from failed step: same run, checkpoints preserved, requeued.
    let authed = match require(&state, &headers, &Method::POST, "run", None) { Ok(a)=>a, Err(r)=>return r };
    let db = state.db.lock();
    let run = match run_json(&db, &rid) { Some(r)=>r, None=>return err(StatusCode::NOT_FOUND,"run not found") };
    if !["failed","unknown","cancelled"].contains(&run["status"].as_str().unwrap_or("")) {
        return err(StatusCode::BAD_REQUEST, "only failed/unknown/cancelled runs can resume");
    }
    let mut inputs = run["inputs"].clone(); inputs["_resume"] = json!(true);
    let _ = db.execute("UPDATE runs SET status='queued',inputs_json=?1,summary_json='{}',finished=0,lease_expiry=0 WHERE id=?2",
        params![inputs.to_string(), rid]);
    drop(db);
    state.audit(&authed.user.username,"run.resume",&format!("run:{rid}"),&json!({}));
    let db = state.db.lock();
    ok(run_json(&db, &rid).unwrap())
}
async fn run_retry_failed(State(state): State<AppState>, headers: HeaderMap, Path(rid): Path<String>) -> Response {
    // Retry failed nodes only: new run limited to failed hosts.
    let authed = match require(&state, &headers, &Method::POST, "run", None) { Ok(a)=>a, Err(r)=>return r };
    let run = { let db = state.db.lock(); run_json(&db, &rid) };
    let run = match run { Some(r)=>r, None=>return err(StatusCode::NOT_FOUND,"run not found") };
    let failed: Vec<String> = run["summary"]["failed_hosts"].as_array()
        .map(|a| a.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
    if failed.is_empty() { return err(StatusCode::BAD_REQUEST, "no failed hosts recorded for this run"); }
    let mut inputs = run["inputs"].clone(); inputs["_limit"] = json!(failed.join(","));
    match create_run(&state, run["project_id"].as_str().unwrap_or(""), run["template_id"].as_str(), None,
                     inputs, &authed.user.username, "", None) {
        Ok(new_run) => ok(new_run), Err(e) => err(StatusCode::BAD_REQUEST, &e),
    }
}
// Approvals
async fn list_approvals(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "read", None) { return r; }
    let db = state.db.lock();
    let mut stmt = db.prepare("SELECT id,run_id,project_id,node_id,status,decided_by,expires,created FROM approvals ORDER BY created DESC LIMIT 100").unwrap();
    let rows: Vec<Value> = stmt.query_map([], |r| Ok(json!({"id":r.get::<_,String>(0)?,"run_id":r.get::<_,String>(1)?,"project_id":r.get::<_,String>(2)?,"node_id":r.get::<_,String>(3)?,"status":r.get::<_,String>(4)?,"decided_by":r.get::<_,String>(5)?,"expires":r.get::<_,i64>(6)?,"created":r.get::<_,i64>(7)?})))
        .map(|rows| rows.flatten().collect()).unwrap_or_default();
    ok(json!({"approvals":rows}))
}
async fn decide_approval(State(state): State<AppState>, headers: HeaderMap, Path(aid): Path<String>, Json(body): Json<Value>) -> Response {
    // Approver permission required; link nonce alone never bypasses RBAC.
    let authed = match require(&state, &headers, &Method::POST, "approve", None) { Ok(a)=>a, Err(r)=>return r };
    let decision = body["decision"].as_str().unwrap_or("");
    if !["approved","rejected"].contains(&decision) { return err(StatusCode::BAD_REQUEST, "decision must be approved|rejected"); }
    let db = state.db.lock();
    let updated = db.execute("UPDATE approvals SET status=?1,decided_by=?2,decided=?3 WHERE id=?4 AND status='pending' AND expires>?3",
        params![decision, authed.user.username, now(), aid]).unwrap_or(0);
    if updated == 0 { return err(StatusCode::CONFLICT, "approval not pending (already decided/expired, single-use)"); }
    drop(db);
    state.audit(&authed.user.username,"approval.decide",&format!("approval:{aid}"),&json!({"decision":decision}));
    ok(json!({"ok":true,"decision":decision}))
}
// Audit / analytics / settings
async fn list_audit(State(state): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String,String>>) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "*", None) { return r; }
    let limit: i64 = q.get("limit").and_then(|v| v.parse().ok()).unwrap_or(200);
    let db = state.db.lock();
    let mut stmt = db.prepare("SELECT seq,ts,actor,action,object,detail,hash FROM audit ORDER BY seq DESC LIMIT ?1").unwrap();
    let mut rows: Vec<Value> = stmt.query_map(params![limit], |r| Ok(json!({"seq":r.get::<_,i64>(0)?,"ts":r.get::<_,i64>(1)?,"actor":r.get::<_,String>(2)?,"action":r.get::<_,String>(3)?,"object":r.get::<_,String>(4)?,"detail":serde_json::from_str::<Value>(&r.get::<_,String>(5)?).unwrap_or(json!({})),"hash":r.get::<_,String>(6)?})))
        .map(|rows| rows.flatten().collect()).unwrap_or_default();
    if let Some(actor) = q.get("actor") { rows.retain(|r| r["actor"].as_str()==Some(actor.as_str())); }
    if let Some(action) = q.get("action") { rows.retain(|r| r["action"].as_str().map(|a| a.contains(action.as_str())).unwrap_or(false)); }
    ok(json!({"audit":rows,"chain_valid":verify_audit_chain(&db)}))
}
async fn export_audit(State(state): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String,String>>) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "*", None) { return r; }
    let format = q.get("format").map(|s| s.as_str()).unwrap_or("json");
    let db = state.db.lock();
    let mut stmt = db.prepare("SELECT seq,ts,actor,action,object,detail,hash FROM audit ORDER BY seq").unwrap();
    let rows: Vec<(i64,i64,String,String,String,String,String)> = stmt.query_map([], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?)))
        .map(|rows| rows.flatten().collect()).unwrap_or_default();
    match format {
        "cef" => {
            let body: Vec<String> = rows.iter().map(|(seq,ts,actor,action,object,_,hash)|
                format!("CEF:0|RunForge|RunForge|0.1|{}|{}|5|rt={} suser={} cs1={} cs1Label=object cs2={} cs2Label=hash cn1={}",
                    action, action, ts*1000, actor, object, hash, seq)).collect();
            ([(header::CONTENT_TYPE,"text/plain")], body.join("\n")).into_response()
        }
        "syslog" => {
            let body: Vec<String> = rows.iter().map(|(_,ts,actor,action,object,detail,_)| {
                let detail_v: Value = serde_json::from_str(detail).unwrap_or(json!({}));
                format!("<134>{} runforge {} {} {} {}", iso(*ts), actor, action, object, detail_v)
            }).collect();
            ([(header::CONTENT_TYPE,"text/plain")], body.join("\n")).into_response()
        }
        _ => {
            let events: Vec<Value> = rows.iter().map(|(seq,ts,actor,action,object,detail,hash)|
                json!({"seq":seq,"ts":ts,"actor":actor,"action":action,"object":object,
                       "detail":serde_json::from_str::<Value>(detail).unwrap_or(json!({})),"hash":hash})).collect();
            ok(json!({"events":events,"chain_valid":verify_audit_chain(&db)}))
        }
    }
}
async fn analytics(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "read", None) { return r; }
    let db = state.db.lock();
    let count = |sql:&str| db.query_row(sql, [], |r| r.get::<_,i64>(0)).unwrap_or(0);
    let mut by_status = Map::new();
    { let mut stmt = db.prepare("SELECT status,COUNT(*) FROM runs GROUP BY status").unwrap();
      let rows: Vec<(String,i64)> = stmt.query_map([], |r| Ok((r.get::<_,String>(0)?, r.get::<_,i64>(1)?)))
          .map(|rows| rows.flatten().collect()).unwrap_or_default();
      for (s,c) in rows { by_status.insert(s, json!(c)); } }
    let mut per_day = Vec::new();
    { let mut stmt = db.prepare("SELECT date(created,'unixepoch') d,COUNT(*) FROM runs GROUP BY d ORDER BY d DESC LIMIT 14").unwrap();
      per_day = stmt.query_map([], |r| Ok(json!({"day":r.get::<_,String>(0)?,"runs":r.get::<_,i64>(1)?})))
          .map(|rows| rows.flatten().collect()).unwrap_or_default(); }
    let mut templates = Vec::new();
    { let mut stmt = db.prepare("SELECT template_id,COUNT(*),AVG(finished-started) FROM runs WHERE template_id IS NOT NULL AND finished>started GROUP BY template_id").unwrap();
      templates = stmt.query_map([], |r| Ok(json!({"template_id":r.get::<_,String>(0)?,"runs":r.get::<_,i64>(1)?,"avg_duration_secs":r.get::<_,Option<f64>>(2)?})))
          .map(|rows| rows.flatten().collect()).unwrap_or_default(); }
    ok(json!({
        "runs_by_status":by_status,"runs_per_day":per_day,"templates":templates,
        "usage":{"projects":count("SELECT COUNT(*) FROM projects"),"users":count("SELECT COUNT(*) FROM users"),
                 "managed_nodes":count("SELECT COUNT(*) FROM hosts_registry"),
                 "runners":count("SELECT COUNT(*) FROM entities WHERE kind='runner'"),
                 "templates":count("SELECT COUNT(*) FROM entities WHERE kind='template'")},
        "hosts":{"healthy":count("SELECT COUNT(*) FROM hosts_registry WHERE last_outcome='ok'"),
                 "failed":count("SELECT COUNT(*) FROM hosts_registry WHERE last_outcome IN ('failed','unreachable')")},
    }))
}
async fn system_report(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "*", None) { return r; }
    let db = state.db.lock();
    let count = |sql:&str| db.query_row(sql, [], |r| r.get::<_,i64>(0)).unwrap_or(0);
    let settings: Value = {
        let mut stmt = db.prepare("SELECT key,value FROM settings").unwrap();
        let mut map = Map::new();
        let setting_rows: Vec<(String,String)> = stmt.query_map([], |r| Ok((r.get::<_,String>(0)?, r.get::<_,String>(1)?)))
            .map(|rows| rows.flatten().collect()).unwrap_or_default();
        { for (k,v) in setting_rows {
                let lk = k.to_lowercase();
                if lk.contains("secret")||lk.contains("password")||lk.contains("key") { map.insert(k, json!("***")); }
                else { map.insert(k, serde_json::from_str(&v).unwrap_or(json!(v))); }
            }
        }
        Value::Object(map)
    };
    ok(json!({
        "version":"0.1.0","instance_id":state.instance_id,"ui_enabled":state.ui_enabled,
        "data_dir":state.data_dir.to_string_lossy(),
        "db_size_bytes":std::fs::metadata(state.data_dir.join("runforge.db")).map(|m| m.len()).unwrap_or(0),
        "counts":{"projects":count("SELECT COUNT(*) FROM projects"),"runs":count("SELECT COUNT(*) FROM runs"),
                  "users":count("SELECT COUNT(*) FROM users"),"audit":count("SELECT COUNT(*) FROM audit"),
                  "entities":count("SELECT COUNT(*) FROM entities")},
        "audit_chain_valid":verify_audit_chain(&db),
        "capabilities":capabilities_json(&state),"settings_redacted":settings,
        "diagnostic_note":"redacted export; secrets never included",
    }))
}
async fn get_settings(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "*", None) { return r; }
    let db = state.db.lock();
    let mut stmt = db.prepare("SELECT key,value FROM settings").unwrap();
    let mut map = Map::new();
    let setting_rows: Vec<(String,String)> = stmt.query_map([], |r| Ok((r.get::<_,String>(0)?, r.get::<_,String>(1)?)))
        .map(|rows| rows.flatten().collect()).unwrap_or_default();
    { for (k,v) in setting_rows {
            let lk = k.to_lowercase();
            if lk.contains("secret")||lk.contains("password") { map.insert(k, json!("***")); }
            else { map.insert(k, serde_json::from_str(&v).unwrap_or(json!(v))); }
        }
    }
    ok(Value::Object(map))
}
async fn put_settings(State(state): State<AppState>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let authed = match require(&state, &headers, &Method::PUT, "*", None) { Ok(a)=>a, Err(r)=>return r };
    if let Some(obj) = body.as_object() {
        for (k,v) in obj {
            if v.as_str() == Some("***") { continue; }
            let lk = k.to_lowercase();
            let stored = if (lk.contains("secret")||lk.contains("password")) && v.is_string() && !is_encrypted(v.as_str().unwrap()) {
                json!(encrypt(&state.master_key, v.as_str().unwrap()))
            } else { v.clone() };
            state.set_setting(k, &stored);
        }
    }
    state.audit(&authed.user.username,"settings.update","settings",&json!({}));
    ok(json!({"ok":true}))
}
async fn hosts_registry(State(state): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String,String>>) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "read", None) { return r; }
    let db = state.db.lock();
    let pid = q.get("project_id").cloned().unwrap_or_default();
    let mut stmt = db.prepare("SELECT project_id,host,last_outcome,ok,changed,failed,unreachable,last_seen FROM hosts_registry WHERE (?1='' OR project_id=?1) ORDER BY last_seen DESC").unwrap();
    let rows: Vec<Value> = stmt.query_map(params![pid], |r| Ok(json!({"project_id":r.get::<_,String>(0)?,"host":r.get::<_,String>(1)?,"last_outcome":r.get::<_,String>(2)?,"ok":r.get::<_,i64>(3)?,"changed":r.get::<_,i64>(4)?,"failed":r.get::<_,i64>(5)?,"unreachable":r.get::<_,i64>(6)?,"last_seen":r.get::<_,i64>(7)?,"stale":r.get::<_,i64>(7)? < now()-7*86400})))
        .map(|rows| rows.flatten().collect()).unwrap_or_default();
    ok(json!({"hosts":rows}))
}
async fn missed_fires(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "read", None) { return r; }
    let db = state.db.lock();
    let mut stmt = db.prepare("SELECT id,schedule_id,project_id,ts,reason FROM missed_fires ORDER BY ts DESC LIMIT 100").unwrap();
    let rows: Vec<Value> = stmt.query_map([], |r| Ok(json!({"id":r.get::<_,String>(0)?,"schedule_id":r.get::<_,String>(1)?,"project_id":r.get::<_,String>(2)?,"ts":r.get::<_,i64>(3)?,"reason":r.get::<_,String>(4)?})))
        .map(|rows| rows.flatten().collect()).unwrap_or_default();
    ok(json!({"missed_fires":rows}))
}
async fn webhook_debug(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "read", None) { return r; }
    let db = state.db.lock();
    let mut stmt = db.prepare("SELECT id,webhook_id,ts,result,detail FROM webhook_debug ORDER BY ts DESC LIMIT 100").unwrap();
    let rows: Vec<Value> = stmt.query_map([], |r| Ok(json!({"id":r.get::<_,String>(0)?,"webhook_id":r.get::<_,String>(1)?,"ts":r.get::<_,i64>(2)?,"result":r.get::<_,String>(3)?,"detail":serde_json::from_str::<Value>(&r.get::<_,String>(4)?).unwrap_or(json!({}))})))
        .map(|rows| rows.flatten().collect()).unwrap_or_default();
    ok(json!({"debug":rows}))
}
async fn notifications_outbox(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "read", None) { return r; }
    let db = state.db.lock();
    let mut stmt = db.prepare("SELECT id,run_id,channel,status,attempts,created FROM notifications_outbox ORDER BY created DESC LIMIT 100").unwrap();
    let rows: Vec<Value> = stmt.query_map([], |r| Ok(json!({"id":r.get::<_,String>(0)?,"run_id":r.get::<_,String>(1)?,"channel":r.get::<_,String>(2)?,"status":r.get::<_,String>(3)?,"attempts":r.get::<_,i64>(4)?,"created":r.get::<_,i64>(5)?})))
        .map(|rows| rows.flatten().collect()).unwrap_or_default();
    ok(json!({"outbox":rows}))
}
// ACL
async fn acl_evaluate(State(state): State<AppState>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    if let Err(r) = require(&state, &headers, &Method::POST, "read", None) { return r; }
    let username = body["username"].as_str().unwrap_or("");
    let perm = body["permission"].as_str().unwrap_or("read");
    let pid = body["project_id"].as_str();
    let db = state.db.lock();
    let row = db.query_row("SELECT id,role FROM users WHERE username=?1", params![username], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?)));
    match row {
        Ok((uid, role)) => {
            let perms = role_perms(&db, &role);
            drop(db);
            let user = User{id:uid,username:username.into(),role:role.clone(),permissions:perms,must_change:false};
            let allowed = user.can(&state, perm, pid);
            ok(json!({"username":username,"role":role,"permission":perm,"project_id":pid,"allowed":allowed,
                      "reason":if allowed {"role/project membership grants permission"} else {"no role grants this permission"}}))
        }
        Err(_) => err(StatusCode::NOT_FOUND, "user not found"),
    }
}
async fn acl_export(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(r) = require(&state, &headers, &Method::GET, "*", None) { return r; }
    let db = state.db.lock();
    let mut roles = Vec::new();
    { let mut stmt = db.prepare("SELECT name,permissions FROM roles").unwrap();
      roles = stmt.query_map([], |r| Ok(json!({"name":r.get::<_,String>(0)?,"permissions":serde_json::from_str::<Value>(&r.get::<_,String>(1)?).unwrap_or(json!([]))}))).map(|rows| rows.flatten().collect()).unwrap_or_default(); }
    let mut members = Vec::new();
    { let mut stmt = db.prepare("SELECT m.project_id,u.username,m.role FROM project_members m JOIN users u ON u.id=m.user_id").unwrap();
      members = stmt.query_map([], |r| Ok(json!({"project_id":r.get::<_,String>(0)?,"username":r.get::<_,String>(1)?,"role":r.get::<_,String>(2)?}))).map(|rows| rows.flatten().collect()).unwrap_or_default(); }
    // Native YAML-ish export (JSON is valid YAML)
    ok(json!({"runforge_acl":1,"roles":roles,"project_members":members}))
}
async fn acl_import(State(state): State<AppState>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "*", None) { Ok(a)=>a, Err(r)=>return r };
    let db = state.db.lock();
    if let Some(roles) = body["roles"].as_array() {
        for role in roles {
            let _ = db.execute("INSERT INTO roles(id,name,permissions,created) VALUES(?1,?2,?3,?4) ON CONFLICT(name) DO UPDATE SET permissions=?3",
                params![id(), role["name"].as_str().unwrap_or(""), role.get("permissions").cloned().unwrap_or(json!([])).to_string(), now()]);
        }
    }
    if let Some(members) = body["project_members"].as_array() {
        for m in members {
            if let Ok(uid) = db.query_row("SELECT id FROM users WHERE username=?1", params![m["username"].as_str().unwrap_or("")], |r| r.get::<_,String>(0)) {
                let _ = db.execute("INSERT INTO project_members(project_id,user_id,role) VALUES(?1,?2,?3) ON CONFLICT(project_id,user_id) DO UPDATE SET role=?3",
                    params![m["project_id"].as_str().unwrap_or(""), uid, m["role"].as_str().unwrap_or("viewer")]);
            }
        }
    }
    drop(db);
    state.audit(&authed.user.username,"acl.import","acl",&json!({}));
    ok(json!({"ok":true}))
}

// ---------- Backup / restore / DR / master key ----------
async fn backup(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "*", None) { Ok(a)=>a, Err(r)=>return r };
    // SQLite online backup API
    let tmp_db = state.data_dir.join(format!(".backup-{}.db", id()));
    {
        let db = state.db.lock();
        let mut dest = match rusqlite::Connection::open(&tmp_db) { Ok(d)=>d, Err(e)=>return err(StatusCode::INTERNAL_SERVER_ERROR,&e.to_string()) };
        let backup = match rusqlite::backup::Backup::new(&db, &mut dest) { Ok(b)=>b, Err(e)=>return err(StatusCode::INTERNAL_SERVER_ERROR,&e.to_string()) };
        if let Err(e) = backup.run_to_completion(100, std::time::Duration::from_millis(10), None) {
            return err(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string());
        }
    }
    let db_bytes = std::fs::read(&tmp_db).unwrap_or_default();
    let _ = std::fs::remove_file(&tmp_db);
    let canary = encrypt(&state.master_key, "runforge-key-canary");
    let manifest = json!({"runforge_backup":1,"created":now(),"db_sha256":sha256hex(&db_bytes),
                          "key_canary":canary,"note":"master key NOT included; restore requires same key"});
    let mut files = vec![("manifest.json".to_string(), manifest.to_string().into_bytes()),
                         ("runforge.db".to_string(), db_bytes)];
    // project files
    let mut proj_files = Vec::new();
    collect_backup_files(&state.data_dir.join("projects"), &state.data_dir, &mut proj_files);
    files.extend(proj_files);
    let tar = tar_write(&files);
    state.audit(&authed.user.username,"backup.create","backup",&json!({"bytes":tar.len()}));
    ([(header::CONTENT_TYPE,"application/x-tar"),
      (header::CONTENT_DISPOSITION,"attachment; filename=runforge-backup.tar")], tar).into_response()
}
fn collect_backup_files(dir: &std::path::Path, base: &std::path::Path, out: &mut Vec<(String,Vec<u8>)>) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() { collect_backup_files(&p, base, out); }
            else if let (Ok(rel), Ok(bytes)) = (p.strip_prefix(base), std::fs::read(&p)) {
                if bytes.len() < 10_000_000 { out.push((rel.to_string_lossy().to_string(), bytes)); }
            }
        }
    }
}
async fn restore(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "*", None) { Ok(a)=>a, Err(r)=>return r };
    let files = match tar_read(&body) { Ok(f)=>f, Err(e)=>return err(StatusCode::BAD_REQUEST,&e) };
    let manifest = files.iter().find(|(n,_)| n=="manifest.json")
        .and_then(|(_,b)| serde_json::from_slice::<Value>(b).ok());
    let manifest = match manifest { Some(m)=>m, None=>return err(StatusCode::BAD_REQUEST,"manifest.json missing") };
    // canary check: wrong master key detected before restore proceeds
    let canary = manifest["key_canary"].as_str().unwrap_or("");
    if decrypt(&state.master_key, canary).as_deref() != Some("runforge-key-canary") {
        return err(StatusCode::BAD_REQUEST, "master key mismatch: backup was made with a different key (keystore would be unreadable)");
    }
    let db_bytes = match files.iter().find(|(n,_)| n=="runforge.db") { Some((_,b))=>b.clone(), None=>return err(StatusCode::BAD_REQUEST,"runforge.db missing") };
    if sha256hex(&db_bytes) != manifest["db_sha256"].as_str().unwrap_or("") {
        return err(StatusCode::BAD_REQUEST, "backup checksum mismatch");
    }
    // Write restored DB to staging, then swap contents table-by-table via ATTACH
    // (keeps the live connection valid for this process).
    let staging = state.data_dir.join(format!(".restore-{}.db", id()));
    if std::fs::write(&staging, &db_bytes).is_err() { return err(StatusCode::INTERNAL_SERVER_ERROR,"write staging failed"); }
    {
        let db = state.db.lock();
        let attach = format!("ATTACH DATABASE '{}' AS restored", staging.display());
        if db.execute_batch(&attach).is_err() { return err(StatusCode::INTERNAL_SERVER_ERROR,"attach failed"); }
        let tables = ["users","roles","projects","project_members","entities","runs","run_logs","approvals","audit","tf_state","settings","hosts_registry","missed_fires","oauth_apps"];
        for table in tables {
            let _ = db.execute_batch(&format!("DELETE FROM main.{table}; INSERT INTO main.{table} SELECT * FROM restored.{table};"));
        }
        let _ = db.execute_batch("DETACH DATABASE restored;");
    }
    let _ = std::fs::remove_file(&staging);
    for (name, bytes) in &files {
        if name.starts_with("projects/") {
            if let Some(target) = safe_join(&state.data_dir, name) {
                if let Some(parent) = target.parent() { std::fs::create_dir_all(parent).ok(); }
                let _ = std::fs::write(&target, bytes);
            }
        }
    }
    state.audit(&authed.user.username,"backup.restore","backup",&json!({}));
    ok(json!({"ok":true,"restored":true}))
}
async fn dr_push(State(state): State<AppState>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "*", None) { Ok(a)=>a, Err(r)=>return r };
    let peer = body["peer_url"].as_str().unwrap_or("").trim_end_matches('/');
    let token_val = body["token"].as_str().unwrap_or("");
    if peer.is_empty() || token_val.is_empty() { return err(StatusCode::BAD_REQUEST,"peer_url + token required"); }
    // collect definitions + run history (secrets masked)
    let payload = {
        let db = state.db.lock();
        let mut projects = Vec::new();
        { let mut stmt = db.prepare("SELECT id FROM projects").unwrap();
          let pids: Vec<String> = stmt.query_map([], |r| r.get::<_,String>(0)).map(|rows| rows.flatten().collect()).unwrap_or_default();
          drop(stmt);
          for pid in pids { if let Some(p) = project_json(&db, &pid) { projects.push(p); } } }
        let mut entities = Vec::new();
        { let mut stmt = db.prepare("SELECT id,project_id,kind,name,data_json FROM entities WHERE kind IN ('template','workflow','schedule','inventory','variable_group')").unwrap();
          entities = stmt.query_map([], |r| Ok(json!({"id":r.get::<_,String>(0)?,"project_id":r.get::<_,String>(1)?,"kind":r.get::<_,String>(2)?,"name":r.get::<_,String>(3)?,"data":mask_entity_data(&r.get::<_,String>(2)?, &serde_json::from_str::<Value>(&r.get::<_,String>(4)?).unwrap_or(json!({})))}))).map(|rows| rows.flatten().collect()).unwrap_or_default(); }
        let mut runs = Vec::new();
        { let mut stmt = db.prepare("SELECT id FROM runs ORDER BY created DESC LIMIT 500").unwrap();
          let rids: Vec<String> = stmt.query_map([], |r| r.get::<_,String>(0)).map(|rows| rows.flatten().collect()).unwrap_or_default();
          drop(stmt);
          for rid in rids { if let Some(run) = run_json(&db, &rid) { runs.push(run); } } }
        json!({"runforge_dr":1,"projects":projects,"entities":entities,"runs":runs})
    };
    let allow_private = state.setting_bool("allow_private_urls", false);
    match http_send("POST", &format!("{peer}/api/dr/pull"),
                    &[("Content-Type".into(),"application/json".into()),("Authorization".into(),format!("Bearer {token_val}"))],
                    Some(&payload.to_string()), allow_private) {
        Ok((status, _)) if (200..300).contains(&status) => {
            state.audit(&authed.user.username,"dr.push",peer,&json!({}));
            ok(json!({"ok":true,"peer_status":status}))
        }
        Ok((status, body)) => err(StatusCode::BAD_GATEWAY, &format!("peer HTTP {status}: {}", body.chars().take(200).collect::<String>())),
        Err(e) => err(StatusCode::BAD_GATEWAY, &e),
    }
}
async fn dr_pull(State(state): State<AppState>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "*", None) { Ok(a)=>a, Err(r)=>return r };
    let db = state.db.lock();
    let mut imported = 0;
    if let Some(projects) = body["projects"].as_array() {
        for p in projects {
            let _ = db.execute("INSERT INTO projects(id,name,data_json,created,updated) VALUES(?1,?2,?3,?4,?4) ON CONFLICT(id) DO UPDATE SET name=?2,data_json=?3",
                params![p["id"].as_str().unwrap_or(""), p["name"].as_str().unwrap_or(""), p.get("data").cloned().unwrap_or(json!({})).to_string(), now()]);
            imported += 1;
        }
    }
    if let Some(entities) = body["entities"].as_array() {
        for e in entities {
            let _ = db.execute("INSERT INTO entities(id,project_id,kind,name,data_json,created,updated) VALUES(?1,?2,?3,?4,?5,?6,?6) ON CONFLICT(id) DO UPDATE SET name=?4,data_json=?5",
                params![e["id"].as_str().unwrap_or(""), e["project_id"].as_str().unwrap_or(""), e["kind"].as_str().unwrap_or(""),
                        e["name"].as_str().unwrap_or(""), e.get("data").cloned().unwrap_or(json!({})).to_string(), now()]);
            imported += 1;
        }
    }
    if let Some(runs) = body["runs"].as_array() {
        for run in runs {
            let _ = db.execute("INSERT OR IGNORE INTO runs(id,project_id,template_id,workflow_id,kind,status,inputs_json,summary_json,triggered_by,created,started,finished) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
                params![run["id"].as_str().unwrap_or(""), run["project_id"].as_str().unwrap_or(""),
                        run["template_id"].as_str(), run["workflow_id"].as_str(), run["kind"].as_str().unwrap_or("template"),
                        run["status"].as_str().unwrap_or("unknown"), run["inputs"].to_string(), run["summary"].to_string(),
                        run["triggered_by"].as_str().unwrap_or("dr"), run["created"].as_i64().unwrap_or(now()),
                        run["started"].as_i64().unwrap_or(0), run["finished"].as_i64().unwrap_or(0)]);
            imported += 1;
        }
    }
    drop(db);
    state.audit(&authed.user.username,"dr.pull","dr",&json!({"imported":imported}));
    ok(json!({"ok":true,"imported":imported}))
}
async fn master_key_rotate(State(state): State<AppState>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "*", None) { Ok(a)=>a, Err(r)=>return r };
    let new_key_hex = body["new_key_hex"].as_str().unwrap_or("");
    let new_bytes = match hex::decode(new_key_hex) { Ok(b) if b.len()==32=>b, _=>return err(StatusCode::BAD_REQUEST,"new_key_hex must be 64 hex chars") };
    let mut new_key = [0u8;32]; new_key.copy_from_slice(&new_bytes);
    // re-encrypt all entity secret fields + tf state in one pass
    let db = state.db.lock();
    let entities: Vec<(String,String)> = {
        let mut stmt = db.prepare("SELECT id,data_json FROM entities").unwrap();
        stmt.query_map([], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).map(|rows| rows.flatten().collect()).unwrap_or_default()
    };
    fn reencrypt(v: &mut Value, old: &[u8;32], new: &[u8;32]) {
        match v {
            Value::String(s) => { if is_encrypted(s) { if let Some(p) = decrypt(old, s) { *s = encrypt(new, &p); } } }
            Value::Array(a) => a.iter_mut().for_each(|x| reencrypt(x, old, new)),
            Value::Object(o) => o.values_mut().for_each(|x| reencrypt(x, old, new)),
            _ => {}
        }
    }
    for (eid, data_str) in entities {
        let mut data: Value = serde_json::from_str(&data_str).unwrap_or(json!({}));
        reencrypt(&mut data, &state.master_key, &new_key);
        let _ = db.execute("UPDATE entities SET data_json=?1 WHERE id=?2", params![data.to_string(), eid]);
    }
    let tf_rows: Vec<(String,String,String)> = {
        let mut stmt = db.prepare("SELECT project_id,workspace,state_enc FROM tf_state").unwrap();
        stmt.query_map([], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?))).map(|rows| rows.flatten().collect()).unwrap_or_default()
    };
    for (pid, ws, enc) in tf_rows {
        if let Some(plain) = decrypt(&state.master_key, &enc) {
            let _ = db.execute("UPDATE tf_state SET state_enc=?1 WHERE project_id=?2 AND workspace=?3",
                params![encrypt(&new_key, &plain), pid, ws]);
        }
    }
    drop(db);
    // persist new key file; process must restart to use it (documented)
    let _ = write_0600(&state.data_dir.join("master.key"), new_key_hex.as_bytes());
    state.audit(&authed.user.username,"master_key.rotate","master-key",&json!({}));
    ok(json!({"ok":true,"note":"restart RunForge to load the new master key; old key file replaced"}))
}
async fn master_key_export(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "*", None) { Ok(a)=>a, Err(r)=>return r };
    state.audit(&authed.user.username,"master_key.export","master-key",&json!({"warning":"escrow export"}));
    ok(json!({"master_key_hex":hex::encode(*state.master_key),"warning":"store in a vault; anyone with this key can decrypt the keystore"}))
}

// ---------- Webhooks / callbacks ----------
async fn webhook_inbound(State(state): State<AppState>, headers: HeaderMap, Path(hid): Path<String>, body: Bytes) -> Response {
    if body.len() > 1_000_000 { return err(StatusCode::PAYLOAD_TOO_LARGE, "payload >1MB"); }
    let (pid, _name, data) = { let db = state.db.lock();
        match db.query_row("SELECT project_id,name,data_json FROM entities WHERE id=?1 AND kind IN ('webhook','event_rule')", params![hid],
            |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?))) {
            Ok((pid,name,d)) => (pid,name,serde_json::from_str::<Value>(&d).unwrap_or(json!({}))),
            Err(_) => return err(StatusCode::NOT_FOUND, "webhook not found"),
        } };
    let secret = data.get("secret").and_then(|v| v.as_str()).map(|s| {
        if is_encrypted(s) { decrypt(&state.master_key, s).unwrap_or_default() } else { s.to_string() } }).unwrap_or_default();
    let body_str = String::from_utf8_lossy(&body).to_string();
    let payload: Value = serde_json::from_str(&body_str).unwrap_or(json!({"raw":body_str}));
    let debug = |state: &AppState, result: &str, detail: Value| {
        let secrets = state.all_secret_values();
        let detail = redact_json(&detail, &secrets);
        let db = state.db.lock();
        let _ = db.execute("INSERT INTO webhook_debug(id,webhook_id,ts,result,detail) VALUES(?1,?2,?3,?4,?5)",
            params![id(), hid, now(), result, detail.to_string()]);
    };
    // auth: HMAC + timestamp replay window (per-source, mandatory if secret set)
    if !secret.is_empty() {
        let ts_str = headers.get("x-rf-timestamp").and_then(|v| v.to_str().ok()).unwrap_or("");
        let ts: i64 = ts_str.parse().unwrap_or(0);
        if (now() - ts).abs() > 300 {
            debug(&state, "rejected", json!({"reason":"timestamp outside replay window","payload":payload}));
            return err(StatusCode::UNAUTHORIZED, "timestamp outside replay window");
        }
        let sig = headers.get("x-rf-signature").and_then(|v| v.to_str().ok()).unwrap_or("");
        let expect = format!("sha256={}", hex::encode(hmac_sha256(secret.as_bytes(), format!("{ts_str}.{body_str}").as_bytes())));
        if !ct_eq(sig, &expect) {
            debug(&state, "rejected", json!({"reason":"bad signature","payload":payload}));
            state.audit("webhook", "webhook.rejected", &format!("webhook:{hid}"), &json!({"reason":"bad signature"}));
            return err(StatusCode::UNAUTHORIZED, "bad signature");
        }
    } else {
        return err(StatusCode::UNAUTHORIZED, "webhook has no secret configured; refusing unauthenticated trigger");
    }
    // conditions (JSONPath-ish, all/any)
    let conditions = data.get("conditions").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let match_mode = data.get("match").and_then(|v| v.as_str()).unwrap_or("all");
    let results: Vec<bool> = conditions.iter().map(|c| condition_match(&payload, c)).collect();
    let matched = if conditions.is_empty() { true }
        else if match_mode == "any" { results.iter().any(|r| *r) }
        else { results.iter().all(|r| *r) };
    if !matched {
        debug(&state, "no_match", json!({"conditions":results,"payload":payload}));
        return ok(json!({"ok":true,"matched":false}));
    }
    // batch-key dedupe
    if let Some(batch_path) = data.get("batch_key").and_then(|v| v.as_str()) {
        let key = jsonpath_get(&payload, batch_path).map(|v| v.to_string()).unwrap_or_default();
        let window = data.get("batch_window_secs").and_then(|v| v.as_i64()).unwrap_or(60);
        let db = state.db.lock();
        let recent: i64 = db.query_row("SELECT COUNT(*) FROM webhook_batches WHERE batch_key=?1 AND webhook_id=?2 AND ts>?3",
            params![key, hid, now()-window], |r| r.get(0)).unwrap_or(0);
        if recent > 0 {
            drop(db);
            debug(&state, "deduped", json!({"batch_key":key}));
            return ok(json!({"ok":true,"matched":true,"deduped":true}));
        }
        let _ = db.execute("INSERT OR REPLACE INTO webhook_batches(batch_key,webhook_id,ts) VALUES(?1,?2,?3)", params![key, hid, now()]);
    }
    // scoped launch: only the configured template/workflow
    let inputs = data.get("inputs").cloned().unwrap_or(json!({}));
    let mut inputs = inputs;
    inputs["_webhook_payload"] = payload.clone();
    let result = if let Some(tid) = data.get("template_id").and_then(|v| v.as_str()) {
        create_run(&state, &pid, Some(tid), None, inputs, &format!("webhook:{hid}"), "", None)
    } else if let Some(wid) = data.get("workflow_id").and_then(|v| v.as_str()) {
        create_run(&state, &pid, None, Some(wid), inputs, &format!("webhook:{hid}"), "", None)
    } else { Err("webhook has no template_id/workflow_id".into()) };
    match result {
        Ok(run) => {
            debug(&state, "launched", json!({"conditions":results,"run_id":run["id"],"payload":payload}));
            state.audit(&format!("webhook:{hid}"), "webhook.launch", &format!("run:{}", run["id"]), &json!({}));
            (StatusCode::ACCEPTED, Json(json!({"ok":true,"matched":true,"run_id":run["id"]}))).into_response()
        }
        Err(e) => { debug(&state, "error", json!({"error":e})); err(StatusCode::BAD_REQUEST, &e) }
    }
}
async fn provisioning_callback(State(state): State<AppState>, headers: HeaderMap, Path((pid, tid)): Path<(String,String)>, Json(body): Json<Value>) -> Response {
    // Host provisioning callback: token in header, scoped to one template.
    let expected = state.setting("callback_token").and_then(|v| v.as_str().map(|s| {
        if is_encrypted(s) { decrypt(&state.master_key, s).unwrap_or_default() } else { s.to_string() } })).unwrap_or_default();
    let provided = headers.get("x-rf-callback-token").and_then(|v| v.to_str().ok()).unwrap_or("");
    if expected.is_empty() || !ct_eq(provided, &expected) {
        return err(StatusCode::UNAUTHORIZED, "invalid callback token");
    }
    match create_run(&state, &pid, Some(&tid), None, body, "provisioning-callback", "", None) {
        Ok(run) => (StatusCode::ACCEPTED, Json(json!({"ok":true,"run_id":run["id"]}))).into_response(),
        Err(e) => err(StatusCode::BAD_REQUEST, &e),
    }
}

// ---------- Runner protocol ----------
fn runner_auth(state: &AppState, headers: &HeaderMap) -> Result<(String,String,Value), Response> {
    let tok = headers.get("authorization").and_then(|v| v.to_str().ok())
        .and_then(|a| a.strip_prefix("Bearer ")).unwrap_or("");
    if tok.is_empty() { return Err(err(StatusCode::UNAUTHORIZED, "runner token required")); }
    let hash = sha256hex(tok.as_bytes());
    let db = state.db.lock();
    let mut stmt = db.prepare("SELECT id,project_id,name,data_json FROM entities WHERE kind='runner'").unwrap();
    let rows: Vec<(String,String,String,String)> = stmt.query_map([], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))
        .map(|rows| rows.flatten().collect()).unwrap_or_default();
    for (rid, pid, name, data_str) in rows {
        let data: Value = serde_json::from_str(&data_str).unwrap_or(json!({}));
        if data["credential_hash"].as_str() == Some(&hash) {
            return Ok((rid, pid, {
                let mut d = data; d["_name"] = json!(name); d
            }));
        }
    }
    Err(err(StatusCode::UNAUTHORIZED, "invalid runner credential"))
}
async fn runner_register(State(state): State<AppState>, Json(body): Json<Value>) -> Response {
    let enrollment = body["enrollment_token"].as_str().unwrap_or("");
    if enrollment.is_empty() { return err(StatusCode::BAD_REQUEST, "enrollment_token required"); }
    let hash = sha256hex(enrollment.as_bytes());
    let found = { let db = state.db.lock();
        let mut stmt = db.prepare("SELECT id,project_id,name,data_json FROM entities WHERE kind='runner'").unwrap();
        let rows: Vec<(String,String,String,String)> = stmt.query_map([], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))
            .map(|rows| rows.flatten().collect()).unwrap_or_default();
        rows.into_iter().find(|(_,_,_,d)| {
            serde_json::from_str::<Value>(d).map(|v| v["enrollment_token_hash"].as_str()==Some(&hash)).unwrap_or(false)
        }) };
    let (rid, pid, _name, data_str) = match found { Some(v)=>v, None=>return err(StatusCode::UNAUTHORIZED,"invalid enrollment token") };
    let credential = token();
    { let db = state.db.lock();
      let mut data: Value = serde_json::from_str(&data_str).unwrap_or(json!({}));
      data["credential_hash"] = json!(sha256hex(credential.as_bytes()));
      data["enrollment_token_hash"] = json!(""); // single-use enrollment
      data["status"] = json!("online");
      data["last_seen"] = json!(now());
      if let Some(tags) = body.get("tags") { data["tags"] = tags.clone(); }
      let _ = db.execute("UPDATE entities SET data_json=?1,updated=?2 WHERE id=?3", params![data.to_string(), now(), rid]); }
    state.audit("runner", "runner.register", &format!("runner:{rid}"), &json!({"project_id":pid}));
    ok(json!({"runner_id":rid,"project_id":pid,"credential":credential,"protocol_version":1}))
}
async fn runner_heartbeat(State(state): State<AppState>, headers: HeaderMap, Json(_body): Json<Value>) -> Response {
    let (rid, _pid, _data) = match runner_auth(&state, &headers) { Ok(v)=>v, Err(r)=>return r };
    let db = state.db.lock();
    if let Some((name, mut data)) = db.query_row("SELECT name,data_json FROM entities WHERE id=?1", params![rid],
        |r| Ok((r.get::<_,String>(0)?, serde_json::from_str::<Value>(&r.get::<_,String>(1)?).unwrap_or(json!({}))))).ok() {
        let _ = name;
        if data["status"].as_str() != Some("draining") { data["status"] = json!("online"); }
        data["last_seen"] = json!(now());
        let _ = db.execute("UPDATE entities SET data_json=?1 WHERE id=?2", params![data.to_string(), rid]);
    }
    ok(json!({"ok":true,"server_time":now()}))
}
async fn runner_claim(State(state): State<AppState>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let (rid, runner_pid, runner_data) = match runner_auth(&state, &headers) { Ok(v)=>v, Err(r)=>return r };
    if runner_data["status"].as_str() == Some("draining") { return ok(json!({"run":null,"draining":true})); }
    let runner_tags: Vec<String> = body.get("tags").and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
        .unwrap_or_else(|| runner_data["tags"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()).unwrap_or_default());
    let global = runner_data.get("global").and_then(|v| v.as_bool()).unwrap_or(false);
    let candidates: Vec<(String,String,String)> = {
        let db = state.db.lock();
        let mut stmt = db.prepare("SELECT id,project_id,template_id FROM runs WHERE status='queued' AND kind='template' ORDER BY priority DESC,created ASC LIMIT 20").unwrap();
        stmt.query_map([], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,Option<String>>(2)?.unwrap_or_default())))
            .map(|rows| rows.flatten().collect()).unwrap_or_default()
    };
    for (run_id, pid, tid) in candidates {
        if !global && pid != runner_pid { continue; } // scoped claim: own project only
        let tdata = { let db = state.db.lock();
            match get_entity(&db, &pid, "template", &tid) { Some((_,d))=>d, None=>continue } };
        let required_tags: Vec<String> = tdata.get("runner_tags").and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
        if required_tags.is_empty() { continue; } // local executor territory
        if !required_tags.iter().all(|t| runner_tags.contains(t)) { continue; }
        // filter unhealthy hosts if requested
        let claimed = { let db = state.db.lock();
            db.execute("UPDATE runs SET status='running',claimed_by=?1,fencing_gen=fencing_gen+1,lease_expiry=?2,started=CASE WHEN started=0 THEN ?3 ELSE started END WHERE id=?4 AND status='queued'",
                params![format!("runner:{rid}"), now()+180, now(), run_id]).unwrap_or(0) };
        if claimed == 1 {
            let run = { let db = state.db.lock(); run_json(&db, &run_id).unwrap() };
            let fencing = run["fencing_gen"].as_i64().unwrap_or(0);
            match build_payload(&state, &run) {
                Ok(payload) => {
                    log_line(&state, &run_id, "stdout", &format!("[runforge] claimed by runner {} fencing={}", runner_data["_name"].as_str().unwrap_or(""), fencing));
                    return ok(json!({"run":run,"fencing_gen":fencing,"payload":payload,"protocol_version":1}));
                }
                Err(e) => {
                    finish_run(&state, &run_id, fencing, "failed", json!({"error":e}), json!({}));
                    return ok(json!({"run":null}));
                }
            }
        }
    }
    ok(json!({"run":null}))
}
async fn runner_logs(State(state): State<AppState>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let (rid, _pid, _data) = match runner_auth(&state, &headers) { Ok(v)=>v, Err(r)=>return r };
    let run_id = body["run_id"].as_str().unwrap_or("");
    let fencing = body["fencing_gen"].as_i64().unwrap_or(0);
    if !fence_valid(&state, run_id, fencing) {
        return err(StatusCode::CONFLICT, "stale fencing generation; stop executing");
    }
    // renew lease on log upload
    { let db = state.db.lock();
      let _ = db.execute("UPDATE runs SET lease_expiry=?1 WHERE id=?2 AND fencing_gen=?3", params![now()+180, run_id, fencing]); }
    let secrets = state.all_secret_values();
    if let Some(lines) = body["lines"].as_array() {
        let db = state.db.lock();
        for entry in lines {
            let seq = entry["seq"].as_i64().unwrap_or(0);
            let line = redact(entry["line"].as_str().unwrap_or(""), &secrets);
            // sequenced + idempotent (PK run_id,seq)
            let _ = db.execute("INSERT OR IGNORE INTO run_logs(run_id,seq,ts,stream,line) VALUES(?1,?2,?3,?4,?5)",
                params![run_id, 1_000_000 + seq, now(), entry["stream"].as_str().unwrap_or("stdout"), line]);
        }
    }
    let _ = rid;
    ok(json!({"ok":true,"cancel_requested":cancel_requested(&state, run_id)}))
}
async fn runner_complete(State(state): State<AppState>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let (_rid, _pid, _data) = match runner_auth(&state, &headers) { Ok(v)=>v, Err(r)=>return r };
    let run_id = body["run_id"].as_str().unwrap_or("");
    let fencing = body["fencing_gen"].as_i64().unwrap_or(0);
    let status = body["status"].as_str().unwrap_or("failed");
    if !["success","failed","cancelled","unknown"].contains(&status) { return err(StatusCode::BAD_REQUEST,"bad status"); }
    finish_run(&state, run_id, fencing, status,
               body.get("summary").cloned().unwrap_or(json!({})),
               body.get("step_state").cloned().unwrap_or(json!({})));
    ok(json!({"ok":true}))
}
async fn runner_cancel_check(State(state): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String,String>>) -> Response {
    if let Err(r) = runner_auth(&state, &headers) { return r; }
    let run_id = q.get("run_id").cloned().unwrap_or_default();
    let fencing: i64 = q.get("fencing_gen").and_then(|v| v.parse().ok()).unwrap_or(0);
    // renew lease
    { let db = state.db.lock();
      let _ = db.execute("UPDATE runs SET lease_expiry=?1 WHERE id=?2 AND fencing_gen=?3 AND status='running'", params![now()+180, run_id, fencing]); }
    ok(json!({"cancel_requested":cancel_requested(&state,&run_id),"fence_valid":fence_valid(&state,&run_id,fencing)}))
}

// ---------- Terraform HTTP backend ----------
fn tf_auth(state: &AppState, headers: &HeaderMap, pid: &str, write: bool) -> Result<Authed, Response> {
    require(state, headers, if write {&Method::POST} else {&Method::GET}, if write {"run"} else {"read"}, Some(pid))
        .or_else(|_| {
            // Terraform CLI cannot send CSRF; allow Bearer token auth (require already handles Bearer without CSRF)
            authenticate(state, headers).and_then(|a| {
                if a.user.can(state, if write {"run"} else {"read"}, Some(pid)) { Ok(a) }
                else { Err(err(StatusCode::FORBIDDEN,"permission required")) }
            })
        })
}
async fn tf_get_state(State(state): State<AppState>, headers: HeaderMap, Path((pid, ws)): Path<(String,String)>) -> Response {
    if let Err(r) = tf_auth(&state, &headers, &pid, false) { return r; }
    let db = state.db.lock();
    let row = db.query_row("SELECT state_enc FROM tf_state WHERE project_id=?1 AND workspace=?2", params![pid, ws], |r| r.get::<_,String>(0)).ok();
    match row {
        Some(enc) => match decrypt(&state.master_key, &enc) {
            Some(plain) => ([(header::CONTENT_TYPE,"application/json")], plain).into_response(),
            None => err(StatusCode::INTERNAL_SERVER_ERROR, "state decrypt failed (master key?)"),
        },
        None => err(StatusCode::NOT_FOUND, "no state"),
    }
}
async fn tf_post_state(State(state): State<AppState>, headers: HeaderMap, Path((pid, ws)): Path<(String,String)>, Query(q): Query<HashMap<String,String>>, body: Bytes) -> Response {
    let authed = match tf_auth(&state, &headers, &pid, true) { Ok(a)=>a, Err(r)=>return r };
    let lock_id = q.get("ID").cloned().unwrap_or_default();
    let db = state.db.lock();
    let current_lock: String = db.query_row("SELECT lock_id FROM tf_state WHERE project_id=?1 AND workspace=?2", params![pid, ws], |r| r.get(0)).unwrap_or_default();
    if !current_lock.is_empty() && !lock_id.is_empty() && current_lock != lock_id {
        return err(StatusCode::CONFLICT, "state is locked by another holder");
    }
    let plain = String::from_utf8_lossy(&body).to_string();
    let _ = db.execute("INSERT INTO tf_state(project_id,workspace,state_enc,version) VALUES(?1,?2,?3,1)
        ON CONFLICT(project_id,workspace) DO UPDATE SET state_enc=?3,version=version+1",
        params![pid, ws, encrypt(&state.master_key, &plain)]);
    drop(db);
    state.audit(&authed.user.username,"tf.state_write",&format!("tf:{pid}/{ws}"),&json!({}));
    ok(json!({"ok":true}))
}
async fn tf_lock(State(state): State<AppState>, headers: HeaderMap, method: Method, Path((pid, ws)): Path<(String,String)>, body: Bytes) -> Response {
    let authed = match tf_auth(&state, &headers, &pid, true) { Ok(a)=>a, Err(r)=>return r };
    let info: Value = serde_json::from_slice(&body).unwrap_or(json!({}));
    let lock_id = info["ID"].as_str().unwrap_or("").to_string();
    let ttl = state.setting("tf_lock_ttl_secs").and_then(|v| v.as_i64()).unwrap_or(3600);
    let db = state.db.lock();
    // ensure row exists
    let _ = db.execute("INSERT OR IGNORE INTO tf_state(project_id,workspace,state_enc) VALUES(?1,?2,'')", params![pid, ws]);
    let (current, expiry): (String,i64) = db.query_row("SELECT lock_id,lock_expiry FROM tf_state WHERE project_id=?1 AND workspace=?2",
        params![pid, ws], |r| Ok((r.get(0)?,r.get(1)?))).unwrap_or_default();
    match method.as_str() {
        "LOCK" => {
            if !current.is_empty() && current != lock_id && expiry > now() {
                let holder: String = db.query_row("SELECT lock_info FROM tf_state WHERE project_id=?1 AND workspace=?2", params![pid, ws], |r| r.get(0)).unwrap_or_default();
                return (StatusCode::LOCKED, Json(serde_json::from_str::<Value>(&holder).unwrap_or(json!({"ID":current})))).into_response();
            }
            let _ = db.execute("UPDATE tf_state SET lock_id=?1,lock_info=?2,lock_expiry=?3 WHERE project_id=?4 AND workspace=?5",
                params![lock_id, info.to_string(), now()+ttl, pid, ws]);
            drop(db);
            state.audit(&authed.user.username,"tf.lock",&format!("tf:{pid}/{ws}"),&json!({"lock_id":lock_id}));
            ok(json!({"ok":true}))
        }
        "UNLOCK" => {
            if !current.is_empty() && !lock_id.is_empty() && current != lock_id {
                return err(StatusCode::CONFLICT, "lock held by another ID");
            }
            let _ = db.execute("UPDATE tf_state SET lock_id='',lock_info='',lock_expiry=0 WHERE project_id=?1 AND workspace=?2", params![pid, ws]);
            drop(db);
            state.audit(&authed.user.username,"tf.unlock",&format!("tf:{pid}/{ws}"),&json!({}));
            ok(json!({"ok":true}))
        }
        _ => err(StatusCode::METHOD_NOT_ALLOWED, "use LOCK/UNLOCK"),
    }
}
async fn tf_force_unlock(State(state): State<AppState>, headers: HeaderMap, Path((pid, ws)): Path<(String,String)>) -> Response {
    let authed = match require(&state, &headers, &Method::POST, "*", Some(&pid)) { Ok(a)=>a, Err(r)=>return r };
    let db = state.db.lock();
    let _ = db.execute("UPDATE tf_state SET lock_id='',lock_info='',lock_expiry=0 WHERE project_id=?1 AND workspace=?2", params![pid, ws]);
    drop(db);
    state.audit(&authed.user.username,"tf.force_unlock",&format!("tf:{pid}/{ws}"),&json!({}));
    ok(json!({"ok":true}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn openapi_covers_routes() {
        let spec = openapi();
        for (method, path) in ROUTES {
            assert!(spec["paths"][path][method.to_lowercase()].is_object(), "missing {method} {path} in openapi");
        }
    }
    #[test] fn password_hash() {
        let h = hash_password("correct horse battery");
        assert!(verify_password("correct horse battery", &h));
        assert!(!verify_password("wrong", &h));
    }
}
