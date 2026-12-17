//! Utilities: ids, crypto, cron, TOTP, SSRF guard, SigV4, JSONPath, archives.
use aes_gcm::{aead::{Aead, KeyInit}, Aes256Gcm, Nonce};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use rand::RngCore;
use serde_json::Value;
use sha1::Digest as _;
use sha2::Digest as _;
use std::io::{Read, Write};
use std::net::{IpAddr, ToSocketAddrs};
use std::path::{Component, Path, PathBuf};

pub fn now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) }
pub fn now_ms() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) }
pub fn id() -> String { let mut b=[0u8;12]; rand::thread_rng().fill_bytes(&mut b); hex::encode(b) }
pub fn token() -> String { let mut b=[0u8;32]; rand::thread_rng().fill_bytes(&mut b); format!("rf_{}", hex::encode(b)) }
pub fn sha256hex(s: &[u8]) -> String { hex::encode(sha2::Sha256::digest(s)) }
pub fn hmac_sha256(key: &[u8], msg: &[u8]) -> Vec<u8> {
    let mut k = if key.len() > 64 { sha2::Sha256::digest(key).to_vec() } else { key.to_vec() };
    k.resize(64, 0);
    let ipad: Vec<u8> = k.iter().map(|b| b ^ 0x36).collect();
    let opad: Vec<u8> = k.iter().map(|b| b ^ 0x5c).collect();
    let mut h = sha2::Sha256::new(); h.update(&ipad); h.update(msg);
    let inner = h.finalize();
    let mut h2 = sha2::Sha256::new(); h2.update(&opad); h2.update(&inner);
    h2.finalize().to_vec()
}
pub fn hmac_sha1(key: &[u8], msg: &[u8]) -> Vec<u8> {
    let mut k = if key.len() > 64 { sha1::Sha1::digest(key).to_vec() } else { key.to_vec() };
    k.resize(64, 0);
    let ipad: Vec<u8> = k.iter().map(|b| b ^ 0x36).collect();
    let opad: Vec<u8> = k.iter().map(|b| b ^ 0x5c).collect();
    let mut h = sha1::Sha1::new(); h.update(&ipad); h.update(msg);
    let inner = h.finalize();
    let mut h2 = sha1::Sha1::new(); h2.update(&opad); h2.update(&inner);
    h2.finalize().to_vec()
}
pub fn ct_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() { return false; }
    a.bytes().zip(b.bytes()).fold(0u8, |acc,(x,y)| acc | (x ^ y)) == 0
}
pub fn encrypt(key: &[u8;32], plaintext: &str) -> String {
    let cipher = Aes256Gcm::new_from_slice(key).unwrap();
    let mut nonce = [0u8;12]; rand::thread_rng().fill_bytes(&mut nonce);
    let ct = cipher.encrypt(Nonce::from_slice(&nonce), plaintext.as_bytes()).unwrap_or_default();
    let mut out = nonce.to_vec(); out.extend(ct);
    format!("enc:v1:{}", B64.encode(out))
}
pub fn decrypt(key: &[u8;32], stored: &str) -> Option<String> {
    let raw = B64.decode(stored.strip_prefix("enc:v1:")?).ok()?;
    if raw.len() < 13 { return None; }
    let cipher = Aes256Gcm::new_from_slice(key).ok()?;
    let pt = cipher.decrypt(Nonce::from_slice(&raw[..12]), &raw[12..]).ok()?;
    String::from_utf8(pt).ok()
}
pub fn is_encrypted(s: &str) -> bool { s.starts_with("enc:v1:") }

// ---------- TOTP (RFC 6238, SHA1) ----------
const B32: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
pub fn base32_encode(data: &[u8]) -> String {
    let mut out = String::new(); let mut buf: u32 = 0; let mut bits = 0;
    for &b in data { buf = (buf << 8) | b as u32; bits += 8;
        while bits >= 5 { bits -= 5; out.push(B32[((buf >> bits) & 31) as usize] as char); } }
    if bits > 0 { out.push(B32[((buf << (5 - bits)) & 31) as usize] as char); }
    out
}
pub fn base32_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new(); let mut buf: u32 = 0; let mut bits = 0;
    for c in s.trim().trim_end_matches('=').chars() {
        let v = B32.iter().position(|&x| x as char == c.to_ascii_uppercase())? as u32;
        buf = (buf << 5) | v; bits += 5;
        if bits >= 8 { bits -= 8; out.push((buf >> bits) as u8); }
    }
    Some(out)
}
pub fn totp_code(secret_b32: &str, at_secs: i64) -> Option<String> {
    let key = base32_decode(secret_b32)?;
    let counter = (at_secs / 30) as u64;
    let mac = hmac_sha1(&key, &counter.to_be_bytes());
    let off = (mac[19] & 0x0f) as usize;
    let code = ((mac[off] as u32 & 0x7f) << 24) | ((mac[off+1] as u32) << 16) | ((mac[off+2] as u32) << 8) | mac[off+3] as u32;
    Some(format!("{:06}", code % 1_000_000))
}
pub fn totp_verify(secret_b32: &str, code: &str) -> bool {
    let t = now();
    [-30, 0, 30].iter().any(|d| totp_code(secret_b32, t + d).map(|c| ct_eq(&c, code.trim())).unwrap_or(false))
}

// ---------- Cron (5-field) ----------
fn cron_field_ok(field: &str, min: i64, max: i64) -> bool {
    field.split(',').all(|part| {
        let (range, step) = match part.split_once('/') { Some((r,s)) => (r, s.parse::<i64>().unwrap_or(0)), None => (part, 1) };
        if step <= 0 { return false; }
        if range == "*" { return true; }
        if let Some((a,b)) = range.split_once('-') {
            matches!((a.parse::<i64>(), b.parse::<i64>()), (Ok(a),Ok(b)) if a>=min && b<=max && a<=b)
        } else { range.parse::<i64>().map(|v| v>=min && v<=max).unwrap_or(false) }
    })
}
pub fn cron_valid(expr: &str) -> bool {
    let f: Vec<&str> = expr.split_whitespace().collect();
    f.len() == 5 && cron_field_ok(f[0],0,59) && cron_field_ok(f[1],0,23) && cron_field_ok(f[2],1,31) && cron_field_ok(f[3],1,12) && cron_field_ok(f[4],0,7)
}
fn cron_field_match(field: &str, val: i64) -> bool {
    field.split(',').any(|part| {
        let (range, step) = match part.split_once('/') { Some((r,s)) => (r, s.parse::<i64>().unwrap_or(1)), None => (part, 1) };
        if step <= 0 { return false; }
        if range == "*" { return val % step == 0; }
        if let Some((a,b)) = range.split_once('-') {
            if let (Ok(a),Ok(b)) = (a.parse::<i64>(), b.parse::<i64>()) { return val>=a && val<=b && (val-a)%step==0; }
            false
        } else { range.parse::<i64>().map(|v| v==val).unwrap_or(false) }
    })
}
/// Civil date from unix secs (UTC), Howard Hinnant algorithm.
pub fn civil(secs: i64) -> (i64,i64,i64,i64,i64,i64,i64) { // y,mo,d,h,mi,s,dow(0=Sun)
    let days = secs.div_euclid(86400); let rem = secs.rem_euclid(86400);
    let dow = (days + 4).rem_euclid(7);
    let z = days + 719468;
    let era = z.div_euclid(146097); let doe = z.rem_euclid(146097);
    let yoe = (doe - doe/1460 + doe/36524 - doe/146096) / 365;
    let y = yoe + era*400; let doy = doe - (365*yoe + yoe/4 - yoe/100);
    let mp = (5*doy + 2)/153; let d = doy - (153*mp+2)/5 + 1;
    let mo = if mp < 10 { mp+3 } else { mp-9 };
    let y = if mo <= 2 { y+1 } else { y };
    (y, mo, d, rem/3600, (rem%3600)/60, rem%60, dow)
}
pub fn cron_matches(expr: &str, at_secs: i64, tz_offset_min: i64) -> bool {
    let f: Vec<&str> = expr.split_whitespace().collect();
    if f.len() != 5 { return false; }
    let (_,mo,d,h,mi,_,dow) = civil(at_secs + tz_offset_min*60);
    cron_field_match(f[0],mi) && cron_field_match(f[1],h) && cron_field_match(f[2],d)
        && cron_field_match(f[3],mo) && (cron_field_match(f[4],dow) || (dow==0 && cron_field_match(f[4],7)))
}
pub fn iso(secs: i64) -> String { let (y,mo,d,h,mi,s,_)=civil(secs); format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",y,mo,d,h,mi,s) }

// ---------- Redaction ----------
pub fn redact(text: &str, secrets: &[String]) -> String {
    let mut out = text.to_string();
    for s in secrets { if s.len() >= 4 { out = out.replace(s.as_str(), "***"); } }
    out
}
pub fn redact_json(v: &Value, secrets: &[String]) -> Value {
    match v {
        Value::String(s) => Value::String(redact(s, secrets)),
        Value::Array(a) => Value::Array(a.iter().map(|x| redact_json(x, secrets)).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k,val)| {
            let lk = k.to_lowercase();
            if ["password","secret","token","authorization","api_key","apikey"].iter().any(|w| lk.contains(w)) && val.is_string() {
                (k.clone(), Value::String("***".into()))
            } else { (k.clone(), redact_json(val, secrets)) }
        }).collect()),
        other => other.clone(),
    }
}

// ---------- SSRF guard ----------
pub fn ip_blocked(ip: &IpAddr, allow_private: bool) -> bool {
    let ip = match ip { IpAddr::V6(v6) => match v6.to_ipv4_mapped() { Some(v4) => IpAddr::V4(v4), None => *ip }, v4 => *v4 };
    match ip {
        IpAddr::V4(v4) => {
            if v4.is_link_local() || v4.is_unspecified() || v4.is_broadcast() { return true; } // incl 169.254.169.254
            if !allow_private && (v4.is_private() || v4.is_loopback()) { return true; }
            false
        }
        IpAddr::V6(v6) => {
            let seg = v6.segments();
            if v6.is_unspecified() || (seg[0] & 0xffc0) == 0xfe80 { return true; } // link-local
            if !allow_private && (v6.is_loopback() || (seg[0] & 0xfe00) == 0xfc00) { return true; }
            false
        }
    }
}
pub fn parse_url(url: &str) -> Option<(String,String,u16,String)> { // scheme,host,port,path
    let (scheme, rest) = url.split_once("://")?;
    if scheme != "http" && scheme != "https" { return None; }
    let (authority, path) = match rest.find('/') { Some(i) => (&rest[..i], &rest[i..]), None => (rest, "/") };
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    let (host, port) = if let Some(stripped) = authority.strip_prefix('[') {
        let (h, p) = stripped.split_once(']')?;
        (h.to_string(), p.strip_prefix(':').and_then(|x| x.parse().ok()).unwrap_or(if scheme=="https"{443}else{80}))
    } else if let Some((h,p)) = authority.rsplit_once(':') {
        (h.to_string(), p.parse().unwrap_or(if scheme=="https"{443}else{80}))
    } else { (authority.to_string(), if scheme=="https"{443}else{80}) };
    Some((scheme.to_string(), host, port, path.to_string()))
}
pub fn ssrf_check(url: &str, allow_private: bool) -> Result<(), String> {
    let (_, host, port, _) = parse_url(url).ok_or("invalid URL (http/https only)")?;
    if host.eq_ignore_ascii_case("metadata.google.internal") { return Err("SSRF: metadata host denied".into()); }
    let addrs: Vec<_> = (host.as_str(), port).to_socket_addrs().map_err(|e| format!("DNS: {e}"))?.collect();
    if addrs.is_empty() { return Err("DNS: no addresses".into()); }
    for a in &addrs { if ip_blocked(&a.ip(), allow_private) { return Err(format!("SSRF: {} resolves to blocked {}", host, a.ip())); } }
    Ok(())
}
/// HTTP GET with SSRF check + redirect revalidation (max 3).
pub fn http_get(url: &str, headers: &[(String,String)], allow_private: bool) -> Result<(u16,String), String> {
    let mut current = url.to_string();
    for _ in 0..=3 {
        ssrf_check(&current, allow_private)?;
        let agent = ureq::Agent::config_builder().max_redirects(0).timeout_global(Some(std::time::Duration::from_secs(20))).build().new_agent();
        let mut req = agent.get(&current);
        for (k,v) in headers { req = req.header(k, v); }
        let mut resp = req.call().map_err(|e| e.to_string())?;
        let status = resp.status().as_u16();
        if [301,302,303,307,308].contains(&status) {
            if let Some(loc) = resp.headers().get("location").and_then(|v| v.to_str().ok()) {
                current = if loc.starts_with("http") { loc.to_string() } else {
                    let (s,h,p,_) = parse_url(&current).unwrap(); format!("{}://{}:{}{}", s,h,p,loc)
                };
                continue;
            }
        }
        let body = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
        return Ok((status, body));
    }
    Err("too many redirects".into())
}
pub fn http_send(method: &str, url: &str, headers: &[(String,String)], body: Option<&str>, allow_private: bool) -> Result<(u16,String), String> {
    ssrf_check(url, allow_private)?;
    let agent = ureq::Agent::config_builder().max_redirects(0).timeout_global(Some(std::time::Duration::from_secs(30))).build().new_agent();
    let mut resp = if method == "GET" || method == "DELETE" {
        let mut req = if method == "DELETE" { agent.delete(url) } else { agent.get(url) };
        for (k,v) in headers { req = req.header(k, v); }
        req.call().map_err(|e| e.to_string())?
    } else {
        let mut req = match method { "PUT"=>agent.put(url), "PATCH"=>agent.patch(url), _=>agent.post(url) };
        for (k,v) in headers { req = req.header(k, v); }
        match body { Some(b) => req.send(b), None => req.send("") }.map_err(|e| e.to_string())?
    };
    let status = resp.status().as_u16();
    let text = resp.body_mut().read_to_string().unwrap_or_default();
    Ok((status, text))
}

// ---------- AWS SigV4 ----------
pub fn sigv4_headers(access: &str, secret: &str, region: &str, service: &str, method: &str, url: &str, payload: &str, extra: &[(String,String)]) -> Vec<(String,String)> {
    let (_, host, _, path) = parse_url(url).unwrap_or(("https".into(),"".into(),443,"/".into()));
    let (y,mo,d,h,mi,s,_) = civil(now());
    let datestamp = format!("{:04}{:02}{:02}", y, mo, d);
    let amzdate = format!("{}T{:02}{:02}{:02}Z", datestamp, h, mi, s);
    let payload_hash = sha256hex(payload.as_bytes());
    let mut hdrs: Vec<(String,String)> = vec![("host".into(), host), ("x-amz-date".into(), amzdate.clone())];
    for (k,v) in extra { hdrs.push((k.to_lowercase(), v.clone())); }
    hdrs.sort();
    let canonical_headers: String = hdrs.iter().map(|(k,v)| format!("{}:{}\n", k, v.trim())).collect();
    let signed: Vec<&str> = hdrs.iter().map(|(k,_)| k.as_str()).collect();
    let (uri, query) = match path.split_once('?') { Some((u,q)) => (u.to_string(), q.to_string()), None => (path, String::new()) };
    let canonical = format!("{}\n{}\n{}\n{}\n{}\n{}", method, uri, query, canonical_headers, signed.join(";"), payload_hash);
    let scope = format!("{}/{}/{}/aws4_request", datestamp, region, service);
    let to_sign = format!("AWS4-HMAC-SHA256\n{}\n{}\n{}", amzdate, scope, sha256hex(canonical.as_bytes()));
    let k_date = hmac_sha256(format!("AWS4{}", secret).as_bytes(), datestamp.as_bytes());
    let k_region = hmac_sha256(&k_date, region.as_bytes());
    let k_service = hmac_sha256(&k_region, service.as_bytes());
    let k_signing = hmac_sha256(&k_service, b"aws4_request");
    let signature = hex::encode(hmac_sha256(&k_signing, to_sign.as_bytes()));
    let auth = format!("AWS4-HMAC-SHA256 Credential={}/{}, SignedHeaders={}, Signature={}", access, scope, signed.join(";"), signature);
    let mut out: Vec<(String,String)> = hdrs.into_iter().filter(|(k,_)| k != "host").collect();
    out.push(("Authorization".into(), auth));
    out
}

// ---------- JSONPath-ish ----------
pub fn jsonpath_get<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    let mut cur = v;
    let p = path.strip_prefix('$').unwrap_or(path);
    for part in p.split('.').filter(|s| !s.is_empty()) {
        if let Some(idx) = part.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            cur = cur.get(idx.parse::<usize>().ok()?)?;
        } else if let Some((name, idx)) = part.split_once('[') {
            cur = cur.get(name)?.get(idx.trim_end_matches(']').parse::<usize>().ok()?)?;
        } else { cur = cur.get(part)?; }
    }
    Some(cur)
}
pub fn condition_match(payload: &Value, cond: &Value) -> bool {
    let path = cond.get("path").and_then(|v| v.as_str()).unwrap_or("$");
    let op = cond.get("op").and_then(|v| v.as_str()).unwrap_or("eq");
    let want = cond.get("value").cloned().unwrap_or(Value::Null);
    let got = jsonpath_get(payload, path);
    match op {
        "exists" => got.is_some(),
        "eq" => got.map(|g| *g == want || g.as_str().map(|s| s == want.as_str().unwrap_or("")).unwrap_or(false)).unwrap_or(false),
        "ne" => got.map(|g| *g != want).unwrap_or(true),
        "contains" => got.and_then(|g| g.as_str()).map(|s| s.contains(want.as_str().unwrap_or("\0"))).unwrap_or(false),
        "regex" => got.and_then(|g| g.as_str()).and_then(|s| regex::Regex::new(want.as_str().unwrap_or("")).ok().map(|r| r.is_match(s))).unwrap_or(false),
        "gt" => got.and_then(|g| g.as_f64()).zip(want.as_f64()).map(|(a,b)| a > b).unwrap_or(false),
        "lt" => got.and_then(|g| g.as_f64()).zip(want.as_f64()).map(|(a,b)| a < b).unwrap_or(false),
        _ => false,
    }
}

// ---------- Paths / archives ----------
pub fn safe_join(base: &Path, rel: &str) -> Option<PathBuf> {
    let mut out = base.to_path_buf();
    for c in Path::new(rel).components() {
        match c { Component::Normal(p) => out.push(p), Component::CurDir => {}, _ => return None }
    }
    if out == base && !rel.is_empty() && rel != "." { return None; }
    Some(out)
}
fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32;256];
    for i in 0..256 { let mut c = i as u32; for _ in 0..8 { c = if c & 1 != 0 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 }; } table[i] = c; }
    let mut crc = 0xFFFFFFFFu32;
    for &b in data { crc = table[((crc ^ b as u32) & 0xff) as usize] ^ (crc >> 8); }
    crc ^ 0xFFFFFFFF
}
/// Extract zip (stored + deflate) with zip-slip/bomb guards. Returns file list.
pub fn unzip_to(bytes: &[u8], dest: &Path, max_total: u64, max_files: usize) -> Result<Vec<String>, String> {
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let mut pos = 0usize; let mut files = Vec::new(); let mut total: u64 = 0;
    while pos + 30 <= bytes.len() {
        if &bytes[pos..pos+4] != b"PK\x03\x04" { break; }
        let method = u16::from_le_bytes([bytes[pos+8], bytes[pos+9]]);
        let comp_size = u32::from_le_bytes(bytes[pos+18..pos+22].try_into().unwrap()) as usize;
        let raw_size = u32::from_le_bytes(bytes[pos+22..pos+26].try_into().unwrap()) as u64;
        let name_len = u16::from_le_bytes([bytes[pos+26], bytes[pos+27]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[pos+28], bytes[pos+29]]) as usize;
        let name_start = pos + 30;
        if name_start + name_len + extra_len > bytes.len() { return Err("corrupt zip".into()); }
        let name = String::from_utf8_lossy(&bytes[name_start..name_start+name_len]).to_string();
        let data_start = name_start + name_len + extra_len;
        if comp_size == 0 && raw_size > 0 { return Err("zip with data descriptor unsupported; re-zip without streaming".into()); }
        if data_start + comp_size > bytes.len() { return Err("corrupt zip".into()); }
        total += raw_size;
        if total > max_total { return Err("zip bomb guard: uncompressed size limit".into()); }
        if files.len() > max_files { return Err("zip bomb guard: file count limit".into()); }
        let comp = &bytes[data_start..data_start+comp_size];
        if !name.ends_with('/') {
            let target = safe_join(dest, &name).ok_or_else(|| format!("zip-slip denied: {name}"))?;
            let data: Vec<u8> = match method {
                0 => comp.to_vec(),
                8 => { let mut d = flate2::read::DeflateDecoder::new(comp); let mut v = Vec::new();
                       d.by_ref().take(max_total + 1).read_to_end(&mut v).map_err(|e| e.to_string())?; v }
                _ => return Err(format!("unsupported zip method {method}")),
            };
            if data.len() as u64 > max_total { return Err("zip bomb guard".into()); }
            if let Some(parent) = target.parent() { std::fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
            std::fs::write(&target, &data).map_err(|e| e.to_string())?;
            files.push(name);
        }
        pos = data_start + comp_size;
    }
    if files.is_empty() { return Err("no files in zip".into()); }
    Ok(files)
}
pub fn zip_store(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new(); let mut central = Vec::new();
    for (name, data) in files {
        let offset = out.len() as u32; let crc = crc32(data);
        out.extend(b"PK\x03\x04"); out.extend(20u16.to_le_bytes()); out.extend(0u16.to_le_bytes());
        out.extend(0u16.to_le_bytes()); out.extend(0u16.to_le_bytes()); out.extend(0u16.to_le_bytes());
        out.extend(crc.to_le_bytes()); out.extend((data.len() as u32).to_le_bytes()); out.extend((data.len() as u32).to_le_bytes());
        out.extend((name.len() as u16).to_le_bytes()); out.extend(0u16.to_le_bytes());
        out.extend(name.as_bytes()); out.extend(data);
        central.extend(b"PK\x01\x02"); central.extend(20u16.to_le_bytes()); central.extend(20u16.to_le_bytes());
        central.extend(0u16.to_le_bytes()); central.extend(0u16.to_le_bytes()); central.extend(0u16.to_le_bytes()); central.extend(0u16.to_le_bytes());
        central.extend(crc.to_le_bytes()); central.extend((data.len() as u32).to_le_bytes()); central.extend((data.len() as u32).to_le_bytes());
        central.extend((name.len() as u16).to_le_bytes()); central.extend([0u8;12]); central.extend(offset.to_le_bytes()); central.extend(name.as_bytes());
    }
    let cd_start = out.len() as u32; out.extend(&central);
    out.extend(b"PK\x05\x06"); out.extend(0u16.to_le_bytes()); out.extend(0u16.to_le_bytes());
    out.extend((files.len() as u16).to_le_bytes()); out.extend((files.len() as u16).to_le_bytes());
    out.extend((central.len() as u32).to_le_bytes()); out.extend(cd_start.to_le_bytes()); out.extend(0u16.to_le_bytes());
    out
}
/// Minimal ustar writer/reader for backup.
pub fn tar_write(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, data) in files {
        let mut hdr = [0u8;512];
        let nb = name.as_bytes(); let n = nb.len().min(100); hdr[..n].copy_from_slice(&nb[..n]);
        let fields: [(usize,&str);4] = [(100,"0000644\0"),(108,"0000000\0"),(116,"0000000\0"),(124,&format!("{:011o}\0", data.len()))];
        for (off, val) in fields { hdr[off..off+val.len()].copy_from_slice(val.as_bytes()); }
        hdr[136..148].copy_from_slice(format!("{:011o}\0", now()).as_bytes());
        hdr[156] = b'0'; hdr[257..263].copy_from_slice(b"ustar\0"); hdr[263..265].copy_from_slice(b"00");
        for i in 148..156 { hdr[i] = b' '; }
        let sum: u32 = hdr.iter().map(|b| *b as u32).sum();
        hdr[148..156].copy_from_slice(format!("{:06o}\0 ", sum).as_bytes());
        out.extend(&hdr); out.extend(data);
        let pad = (512 - (data.len() % 512)) % 512; out.extend(vec![0u8; pad]);
    }
    out.extend(vec![0u8;1024]);
    out
}
pub fn tar_read(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut out = Vec::new(); let mut pos = 0usize;
    while pos + 512 <= bytes.len() {
        let hdr = &bytes[pos..pos+512];
        if hdr.iter().all(|b| *b == 0) { break; }
        let name = String::from_utf8_lossy(&hdr[..100]).trim_end_matches('\0').to_string();
        let size_str = String::from_utf8_lossy(&hdr[124..136]).trim().trim_end_matches('\0').trim().to_string();
        let size = usize::from_str_radix(&size_str, 8).map_err(|_| "corrupt tar".to_string())?;
        let start = pos + 512;
        if start + size > bytes.len() { return Err("corrupt tar".into()); }
        if !name.is_empty() && hdr[156] != b'5' { out.push((name, bytes[start..start+size].to_vec())); }
        pos = start + ((size + 511) / 512) * 512;
    }
    Ok(out)
}
pub fn shell_escape(s: &str) -> String { format!("'{}'", s.replace('\'', "'\\''")) }
pub fn which(bin: &str) -> Option<PathBuf> {
    if bin.contains('/') { let p = PathBuf::from(bin); return if p.exists() { Some(p) } else { None }; }
    std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|d| d.join(bin)).find(|p| p.exists()))
}
pub fn write_0600(path: &Path, content: &[u8]) -> std::io::Result<()> {
    std::fs::write(path, content)?;
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?; }
    Ok(())
}
pub fn gzip(data: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    let _ = e.write_all(data); e.finish().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn cron() {
        assert!(cron_valid("* * * * *")); assert!(cron_valid("*/5 1-3 * * 1,5")); assert!(!cron_valid("99 * * * *")); assert!(!cron_valid("* * *"));
        assert!(cron_matches("0 0 * * *", 0, 0)); // 1970-01-01 00:00 UTC Thu
        assert!(!cron_matches("1 0 * * *", 0, 0));
        assert!(cron_matches("30 5 * * *", 0, 330)); // IST offset
    }
    #[test] fn totp_rfc() {
        // RFC4226 secret "12345678901234567890" base32
        let secret = base32_encode(b"12345678901234567890");
        assert_eq!(totp_code(&secret, 59).unwrap(), "287082");
        assert_eq!(totp_code(&secret, 1111111109).unwrap(), "081804");
    }
    #[test] fn crypto_roundtrip() {
        let key = [7u8;32]; let enc = encrypt(&key, "hello-secret");
        assert!(!enc.contains("hello")); assert_eq!(decrypt(&key, &enc).unwrap(), "hello-secret");
        assert!(decrypt(&[8u8;32], &enc).is_none());
    }
    #[test] fn ssrf_blocks_metadata() {
        assert!(ip_blocked(&"169.254.169.254".parse().unwrap(), true));
        assert!(ip_blocked(&"10.0.0.5".parse().unwrap(), false));
        assert!(!ip_blocked(&"10.0.0.5".parse().unwrap(), true));
        assert!(ip_blocked(&"::ffff:169.254.169.254".parse().unwrap(), true));
        assert!(!ip_blocked(&"8.8.8.8".parse().unwrap(), false));
    }
    #[test] fn zip_slip_and_roundtrip() {
        let dir = std::env::temp_dir().join(format!("rf-test-{}", id()));
        let z = zip_store(&[("a/b.txt".into(), b"hi".to_vec())]);
        let files = unzip_to(&z, &dir, 1_000_000, 100).unwrap();
        assert_eq!(files, vec!["a/b.txt".to_string()]);
        let evil = zip_store(&[("../evil.txt".into(), b"x".to_vec())]);
        assert!(unzip_to(&evil, &dir, 1_000_000, 100).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test] fn tar_roundtrip() {
        let t = tar_write(&[("x.txt".into(), b"data".to_vec())]);
        let r = tar_read(&t).unwrap(); assert_eq!(r[0].0, "x.txt"); assert_eq!(r[0].1, b"data");
    }
    #[test] fn redaction_and_jsonpath() {
        assert_eq!(redact("pw=hunter2 ok", &["hunter2".into()]), "pw=*** ok");
        let v = serde_json::json!({"a":{"b":[1,2]}});
        assert_eq!(jsonpath_get(&v, "$.a.b[1]").unwrap(), &serde_json::json!(2));
        assert!(condition_match(&serde_json::json!({"action":"deploy"}), &serde_json::json!({"path":"$.action","op":"eq","value":"deploy"})));
    }
    #[test] fn sigv4_shape() {
        let h = sigv4_headers("AKID", "secret", "us-east-1", "secretsmanager", "POST", "https://secretsmanager.us-east-1.amazonaws.com/", "{}", &[("content-type".into(),"application/x-amz-json-1.1".into())]);
        assert!(h.iter().any(|(k,v)| k=="Authorization" && v.contains("Credential=AKID/") && v.contains("Signature=")));
    }
}
