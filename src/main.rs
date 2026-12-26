/* =====================================================================
   Renstek Server — işletme içi yerel sunucu (Rust)
   Raspberry Pi, mini PC veya sunucu: Linux, Windows ve macOS'ta çalışır.
   - Renstek PMS, POS ve POSM uygulamalarını aynı ağdaki cihazlara sunar
   - Uygulama verilerini SQLite veritabanında saklar
   - Değişiklikleri bağlı cihazlara anında iletir (Server-Sent Events)
   Tek dosya: çalışmak için başka bir şey gerekmez.
   ===================================================================== */
mod activity;
mod home;
mod license;
mod menu;
mod gmp;
mod print;
mod update;
mod util;

use axum::body::{Body, Bytes};
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::response::Response;
use indexmap::IndexMap;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};
use serde_json::{json, value::RawValue, Value};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use util::*;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_BODY: usize = 20 * 1024 * 1024;
const KEEP_BACKUPS: usize = 14;
pub const APPS: [(&str, &str); 5] = [("renstek-pms", "Renstek PMS"), ("renstek-pmsm", "Renstek PMSM"), ("renstek-pos", "Renstek POS"), ("renstek-posm", "Renstek POSM"), ("renstek-menu", "Renstek Menu")];
const LOGGED: [&str; 2] = ["renstek-pos-v1", "renstek-pms-v1"];
pub const SETUP_KEY: &str = "renstek-setup-v1";
pub const RETENTION: [(i64, &str); 5] = [(7, "1 hafta"), (30, "1 ay"), (90, "3 ay"), (365, "1 yıl"), (0, "Süresiz (silme)")];

/* sunucunun kendi sayfaları ve dosyaları programın içinde gelir */
const KURULUM_HTML: &str = include_str!("../web/kurulum.html");
const KAYITLAR_HTML: &str = include_str!("../web/kayitlar.html");
const ASSETS: [(&str, &[u8]); 4] = [
    ("icon.svg", include_bytes!("../assets/icon.svg")),
    ("icon-180.png", include_bytes!("../assets/icon-180.png")),
    ("icon-192.png", include_bytes!("../assets/icon-192.png")),
    ("icon-512.png", include_bytes!("../assets/icon-512.png")),
];

pub struct Cfg { pub port: u16, pub menu_port: u16, pub host: String, pub apps_dir: PathBuf, pub data_dir: PathBuf }

struct Conn { tx: UnboundedSender<Bytes>, app: String }
#[derive(Default)]
struct Clients { list: HashMap<u64, Conn>, next: u64, apps: IndexMap<String, String> }

pub struct AppState {
    pub cfg: Cfg,
    db: Mutex<Connection>,
    clients: Mutex<Clients>,
    fails: Mutex<IndexMap<IpAddr, (u32, i64)>>,
}
type S = Arc<AppState>;

/* ---------- veritabanı ---------- */
fn open_db(dir: &Path) -> rusqlite::Result<Connection> {
    std::fs::create_dir_all(dir.join("backups")).ok();
    let db = Connection::open(dir.join("renstek.db"))?;
    db.execute_batch("PRAGMA journal_mode = WAL; PRAGMA busy_timeout = 5000;
      CREATE TABLE IF NOT EXISTS docs (key TEXT PRIMARY KEY, version INTEGER NOT NULL, data TEXT NOT NULL, updated INTEGER NOT NULL, client TEXT);
      CREATE TABLE IF NOT EXISTS log (id INTEGER PRIMARY KEY AUTOINCREMENT, t INTEGER NOT NULL, app TEXT NOT NULL, kind TEXT, who TEXT, place TEXT,
        text TEXT NOT NULL, detail TEXT, ref TEXT, client TEXT, s TEXT);
      CREATE INDEX IF NOT EXISTS log_t ON log (t);
      CREATE TABLE IF NOT EXISTS settings (k TEXT PRIMARY KEY, v TEXT NOT NULL);")?;
    Ok(db)
}
pub struct Doc { pub key: String, pub version: i64, pub data: String, pub updated: i64 }
fn get_doc(db: &Connection, key: &str) -> Option<Doc> {
    db.query_row("SELECT key, version, data, updated FROM docs WHERE key = ?", [key], |r| Ok(Doc { key: r.get(0)?, version: r.get(1)?, data: r.get(2)?, updated: r.get(3)? })).optional().ok().flatten()
}
fn all_docs(db: &Connection) -> Vec<Doc> {
    let mut st = db.prepare("SELECT key, version, data, updated FROM docs ORDER BY key").unwrap();
    st.query_map([], |r| Ok(Doc { key: r.get(0)?, version: r.get(1)?, data: r.get(2)?, updated: r.get(3)? })).unwrap().filter_map(Result::ok).collect()
}
pub struct Meta { pub key: String, pub version: i64, pub size: i64, pub updated: i64 }
pub fn meta(db: &Connection) -> Vec<Meta> {
    let mut st = db.prepare("SELECT key, version, length(data), updated FROM docs ORDER BY key").unwrap();
    st.query_map([], |r| Ok(Meta { key: r.get(0)?, version: r.get(1)?, size: r.get(2)?, updated: r.get(3)? })).unwrap().filter_map(Result::ok).collect()
}
fn meta_json(db: &Connection) -> Value {
    Value::Array(meta(db).into_iter().map(|m| json!({ "key": m.key, "version": m.version, "size": m.size, "updated": m.updated })).collect())
}
fn get_setting(db: &Connection, k: &str) -> Option<Value> {
    db.query_row("SELECT v FROM settings WHERE k = ?", [k], |r| r.get::<_, String>(0)).optional().ok().flatten().and_then(|v| serde_json::from_str(&v).ok())
}
fn set_setting(db: &Connection, k: &str, v: &Value) {
    db.execute("INSERT INTO settings (k, v) VALUES (?, ?) ON CONFLICT (k) DO UPDATE SET v = excluded.v", params![k, v.to_string()]).ok();
}
pub fn retention(db: &Connection) -> i64 {
    let d = get_setting(db, "logRetentionDays").map(|v| js_f(Some(&v)) as i64).unwrap_or(365);
    if RETENTION.iter().any(|(x, _)| *x == d) { d } else { 365 }
}
pub fn retention_name(d: i64) -> &'static str { RETENTION.iter().find(|(x, _)| *x == d).map(|x| x.1).unwrap_or("1 yıl") }
pub struct LogStats { pub count: i64, pub oldest: Option<i64>, pub newest: Option<i64> }
pub fn log_stats(db: &Connection) -> LogStats {
    db.query_row("SELECT count(*), min(t), max(t) FROM log", [], |r| Ok(LogStats { count: r.get(0)?, oldest: r.get(1)?, newest: r.get(2)? })).unwrap_or(LogStats { count: 0, oldest: None, newest: None })
}
fn insert_log(db: &Connection, t: i64, e: &activity::Ev, client: &str) -> rusqlite::Result<usize> {
    let srch = tr_lower(&[e.who.as_str(), e.place.as_str(), e.text.as_str(), e.detail.as_str()].join(" "));
    db.execute("INSERT INTO log (t, app, kind, who, place, text, detail, ref, client, s) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        params![t, e.app, e.kind, e.who, e.place, e.text, e.detail, e.r#ref, client, srch])
}

/* ---------- canlı bağlantılar (SSE) ---------- */
impl AppState {
    fn broadcast(&self, event: &str, payload: &Value, only: Option<&dyn Fn(&str) -> bool>) {
        let msg = Bytes::from(format!("event: {}\ndata: {}\n\n", event, payload));
        let c = self.clients.lock().unwrap();
        for conn in c.list.values() {
            if let Some(f) = only { if !f(&conn.app) { continue; } }
            let _ = conn.tx.send(msg.clone());
        }
    }
    fn client_count(&self) -> usize { self.clients.lock().unwrap().list.len() }
    pub fn clients(&self) -> usize { self.client_count() }
    fn log_changed(&self, payload: Value) { self.broadcast("log", &payload, Some(&|a| a == "log" || a == "home")); }
    pub fn db(&self) -> std::sync::MutexGuard<'_, Connection> { self.db.lock().unwrap_or_else(|e| e.into_inner()) }
}
/// Bağlantı kapanınca listeden çıkarır ve kalan cihaz sayısını duyurur.
struct Leave(S, u64);
impl Drop for Leave {
    fn drop(&mut self) {
        self.0.clients.lock().unwrap().list.remove(&self.1);
        let n = self.0.client_count();
        self.0.broadcast("clients", &json!({ "count": n }), None);
    }
}

/* ---------- işlem kayıtları ---------- */
fn record_activity(st: &S, key: &str, prev: &str, next: &Value, client: &str) {
    if !LOGGED.contains(&key) { return; }
    let Ok(prev) = serde_json::from_str::<Value>(prev) else { return };
    let src = st.clients.lock().unwrap().apps.get(client).cloned().unwrap_or_default();
    let events = activity::extract(key, &prev, next, &src);
    if events.is_empty() { return; }
    let now = now_ms();
    {
        let mut db = st.db();
        let Ok(tx) = db.transaction() else { return };
        for e in &events {
            let t = e.t.filter(|t| (now - t).abs() < 7 * 86_400_000).unwrap_or(now);
            if let Err(err) = insert_log(&tx, t, e, client) { eprintln!("Kayıt yazılamadı: {err}"); return; }
        }
        if tx.commit().is_err() { return; }
    }
    st.log_changed(json!({ "added": events.len() }));
}
fn prune_log(st: &AppState) -> usize {
    let db = st.db();
    let days = retention(&db);
    if days == 0 { return 0; }
    let n = db.execute("DELETE FROM log WHERE t < ?", [now_ms() - days * 86_400_000]).unwrap_or(0);
    if n > 0 { println!("{n} eski işlem kaydı silindi (saklama süresi: {})", retention_name(days)); }
    n
}

/* ---------- yedekler: günde bir kez, son 14 gün ---------- */
fn backup_json(db: &Connection) -> Option<String> {
    let docs = all_docs(db);
    if docs.is_empty() { return None; }
    let items: Vec<String> = docs.iter().map(|d| format!("{{\"key\":{},\"version\":{},\"updated\":{},\"data\":{}}}", jstr(&d.key), d.version, d.updated, d.data)).collect();
    Some(format!("{{\"app\":\"renstek-server\",\"version\":{},\"created\":{},\"docs\":[{}]}}", jstr(VERSION), now_ms(), items.join(",")))
}
fn backup(st: &AppState, force: bool) -> Option<String> {
    let dir = st.cfg.data_dir.join("backups");
    let name = format!("renstek-{}.json", chrono::Utc::now().format("%Y-%m-%d"));
    let file = dir.join(&name);
    if !force && file.exists() { return None; }
    let body = backup_json(&st.db())?;
    std::fs::create_dir_all(&dir).ok();
    if let Err(e) = std::fs::write(&file, body) { eprintln!("Yedek alınamadı: {e}"); return None; }
    let mut old: Vec<String> = std::fs::read_dir(&dir).map(|r| r.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.len() == 23 && n.starts_with("renstek-") && n.ends_with(".json")).collect()).unwrap_or_default();
    old.sort();
    let extra = old.len().saturating_sub(KEEP_BACKUPS);
    for n in &old[..extra] { std::fs::remove_file(dir.join(n)).ok(); }
    Some(name)
}

/* ---------- işletme kurulumu ----------
   Kurulum renstek-setup-v1 belgesinde durur; cihazlar yalnızca okur ve kendi verilerine uygular.
   Yönetici şifresi belirlendikten sonra kurulumu yalnızca şifreyi bilen değiştirebilir. */
fn hash_pass(pass: &str, salt: &str) -> Vec<u8> {
    // Node.js crypto.scryptSync(pass, salt, 32) ile aynı: N=16384, r=8, p=1
    let mut out = [0u8; 32];
    let p = scrypt::Params::new(14, 8, 1, 32).unwrap();
    scrypt::scrypt(pass.as_bytes(), salt.as_bytes(), &p, &mut out).ok();
    out.to_vec()
}
fn has_pass(db: &Connection) -> bool { get_setting(db, "adminPass").is_some() }
/// Şifre denetimi: hash veritabanı kilidi dışında, ayrı bir iş parçacığında hesaplanır (scrypt kasıtlı olarak yavaştır).
async fn pass_ok(st: &AppState, pass: &str) -> bool {
    let Some(p) = get_setting(&st.db(), "adminPass") else { return true };
    if pass.is_empty() { return false; }
    let pass = pass.to_string();
    tokio::task::spawn_blocking(move || check_hash(&p, &pass)).await.unwrap_or(false)
}
fn check_hash(p: &Value, pass: &str) -> bool {
    let a = hash_pass(pass, &s(&p, "salt"));
    let b = hex::decode(s(&p, "hash")).unwrap_or_default();
    a.len() == b.len() && a.iter().zip(b.iter()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}
const TOO_MANY: &str = "Çok fazla yanlış deneme. 5 dakika sonra tekrar deneyin.";
impl AppState {
    fn too_many(&self, ip: IpAddr) -> bool { self.fails.lock().unwrap().get(&ip).map(|(n, t)| *n >= 5 && now_ms() - t < 300_000).unwrap_or(false) }
    fn failed(&self, ip: IpAddr) {
        let mut f = self.fails.lock().unwrap();
        let now = now_ms();
        let n = f.get(&ip).filter(|(_, t)| now - t < 300_000).map(|(n, _)| n + 1).unwrap_or(1);
        f.insert(ip, (n, now));
        if f.len() > 500 { f.shift_remove_index(0); }
    }
    fn clear_fails(&self, ip: IpAddr) { self.fails.lock().unwrap().shift_remove(&ip); }
}
/// Şifre gerekiyorsa X-Renstek-Admin başlığını denetler; uymazsa yanıtı döndürür.
async fn admin_check(st: &AppState, ip: IpAddr, headers: &HeaderMap) -> Option<Response> {
    if !has_pass(&st.db()) { return None; }
    if st.too_many(ip) { return Some(json_res(429, &json!({ "error": TOO_MANY }))); }
    let pass = headers.get("x-renstek-admin").and_then(|h| h.to_str().ok())
        .and_then(|h| percent_encoding::percent_decode_str(h).decode_utf8().ok().map(|x| x.to_string())).unwrap_or_default();
    if pass_ok(st, &pass).await { st.clear_fails(ip); return None; }
    st.failed(ip);
    Some(json_res(401, &json!({ "error": "Yönetici şifresi yanlış" })))
}
pub struct SetupInfo { pub done: bool, pub has_pass: bool, pub version: i64, pub updated: i64, pub name: String, pub biz: String }
pub fn setup_info(db: &Connection) -> SetupInfo {
    let r = get_doc(db, SETUP_KEY);
    let d: Value = r.as_ref().and_then(|r| serde_json::from_str(&r.data).ok()).unwrap_or(Value::Null);
    SetupInfo { done: t(&d, "done"), has_pass: has_pass(db), version: r.as_ref().map(|r| r.version).unwrap_or(0), updated: r.as_ref().map(|r| r.updated).unwrap_or(0), name: s(&d, "name"), biz: s(&d, "biz") }
}
fn setup_json(i: &SetupInfo) -> Value { json!({ "done": i.done, "hasPass": i.has_pass, "version": i.version, "updated": i.updated, "name": i.name, "biz": i.biz }) }
fn setup_summary(d: &Value) -> String {
    let floors = arr(d, "floors");
    let rooms: usize = floors.iter().map(|f| f.get("rooms").and_then(|r| r.as_object()).map(|r| r.len()).unwrap_or(0)).sum();
    let outlets = arr(d, "outlets");
    let tables: f64 = outlets.iter().map(|o| arr(o, "areas").iter().map(|x| f(x, "cnt")).sum::<f64>()).sum();
    let biz = s(d, "biz");
    [if biz != "rest" { format!("{} kat, {} oda", floors.len(), rooms) } else { String::new() },
     if biz != "hotel" { format!("{} satış noktası, {} masa", outlets.len(), js_num(tables)) } else { String::new() },
     format!("{} garson", arr(d, "staff").len())].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")
}

/* ---------- yanıt yardımcıları ---------- */
fn res(code: u16, body: impl Into<Body>, ctype: &str, extra: &[(&str, String)]) -> Response {
    let mut r = Response::new(body.into());
    *r.status_mut() = StatusCode::from_u16(code).unwrap_or(StatusCode::OK);
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_str(ctype).unwrap());
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    for (k, v) in extra { if let Ok(v) = HeaderValue::from_str(v) { h.insert(header::HeaderName::from_bytes(k.as_bytes()).unwrap(), v); } }
    r
}
const JSON_T: &str = "application/json; charset=utf-8";
const TEXT_T: &str = "text/plain; charset=utf-8";
pub const HTML_T: &str = "text/html; charset=utf-8";
fn json_res(code: u16, v: &Value) -> Response { res(code, v.to_string(), JSON_T, &[]) }
fn raw_json(code: u16, s: String) -> Response { res(code, s, JSON_T, &[]) }
fn text(code: u16, s: impl Into<String>) -> Response { res(code, s.into(), TEXT_T, &[]) }
fn redirect(code: u16, to: &str) -> Response { let mut r = res(code, Body::empty(), TEXT_T, &[]); r.headers_mut().insert(header::LOCATION, HeaderValue::from_str(to).unwrap()); r }
fn mime(p: &str) -> &'static str {
    match Path::new(p).extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("html") => HTML_T, Some("js") => "text/javascript; charset=utf-8", Some("css") => "text/css; charset=utf-8",
        Some("json") => JSON_T, Some("webmanifest") => "application/manifest+json", Some("svg") => "image/svg+xml",
        Some("png") => "image/png", Some("jpg") | Some("jpeg") => "image/jpeg", Some("ico") => "image/x-icon",
        Some("txt") | Some("md") => TEXT_T, Some("woff2") => "font/woff2", Some("apk") => "application/vnd.android.package-archive",
        _ => "application/octet-stream",
    }
}
fn query(q: Option<&str>) -> HashMap<String, String> {
    let mut m = HashMap::new();
    for part in q.unwrap_or("").split('&').filter(|x| !x.is_empty()) {
        let (k, v) = part.split_once('=').unwrap_or((part, ""));
        let dec = |x: &str| percent_encoding::percent_decode_str(&x.replace('+', " ")).decode_utf8_lossy().to_string();
        m.entry(dec(k)).or_insert_with(|| dec(v));
    }
    m
}
fn valid_key(k: &str) -> bool {
    let b = k.as_bytes();
    !b.is_empty() && b.len() <= 64 && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit()) && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

/* ---------- API ---------- */
async fn api(st: S, ip: IpAddr, method: Method, parts: Vec<String>, q: HashMap<String, String>, headers: HeaderMap, body: Body) -> Response {
    let p1 = parts.get(1).map(|x| x.as_str()).unwrap_or("");
    let p2 = parts.get(2).map(|x| x.as_str());
    let read = |body: Body| async move { axum::body::to_bytes(body, MAX_BODY).await };

    if p1 == "health" && method == Method::GET {
        return json_res(200, &json!({ "app": "renstek-server", "version": VERSION, "time": now_ms(), "clients": st.client_count() }));
    }
    if p1 == "events" && method == Method::GET {
        let (tx, rx) = unbounded_channel::<Bytes>();
        let cid = q.get("client").filter(|x| !x.is_empty()).cloned().unwrap_or_else(|| hex::encode(rand::random::<[u8; 16]>()));
        let app = q.get("app").filter(|x| !x.is_empty()).cloned().unwrap_or_else(|| "?".into());
        let hello = format!("retry: 2000\nevent: hello\ndata: {}\n\n", json!({ "docs": meta(&st.db()).into_iter().map(|m| json!({ "key": m.key, "version": m.version })).collect::<Vec<_>>() }));
        tx.send(Bytes::from(hello)).ok();
        let id = {
            let mut c = st.clients.lock().unwrap();
            c.next += 1;
            let id = c.next;
            c.list.insert(id, Conn { tx, app: app.clone() });
            c.apps.shift_remove(&cid);
            c.apps.insert(cid, app);
            if c.apps.len() > 2000 { c.apps.shift_remove_index(0); }
            id
        };
        let n = st.client_count();
        st.broadcast("clients", &json!({ "count": n }), None);
        let guard = Leave(st.clone(), id);
        let stream = tokio_stream::wrappers::UnboundedReceiverStream::new(rx);
        let stream = futures_util::StreamExt::map(stream, move |b| { let _ = &guard; Ok::<_, std::convert::Infallible>(b) });
        return res(200, Body::from_stream(stream), "text/event-stream", &[("connection", "keep-alive".into()), ("x-accel-buffering", "no".into())]);
    }

    /* --- işlem kayıtları --- */
    if (p1 == "backup" && method == Method::GET) || (p1 == "log" && p2 == Some("csv")) {
        if !license::state(&st.db()).licensed {
            return json_res(402, &json!({ "error": format!("Demo sürümde yedek indirme ve dışa aktarma kapalı. {}", license::CONTACT) }));
        }
    }
    if p1 == "log" {
        let (sql, args) = log_query(&q);
        if parts.len() == 2 && method == Method::GET {
            let num = |k: &str, d: f64| q.get(k).and_then(|v| v.parse::<f64>().ok()).filter(|v| *v != 0.0 && v.is_finite()).unwrap_or(d);
            let limit = num("limit", 100.0).clamp(1.0, 500.0) as i64;
            let offset = num("offset", 0.0).max(0.0) as i64;
            let db = st.db();
            let mut a = args.clone();
            a.push(rusqlite::types::Value::Integer(limit + 1));
            a.push(rusqlite::types::Value::Integer(offset));
            let mut stmt = db.prepare(&format!("SELECT id, t, app, kind, who, place, text, detail, ref FROM log{sql} ORDER BY t DESC, id DESC LIMIT ? OFFSET ?")).unwrap();
            let items: Vec<Value> = stmt.query_map(params_from_iter(a.iter()), |r| Ok(json!({ "id": r.get::<_, i64>(0)?, "t": r.get::<_, i64>(1)?, "app": r.get::<_, String>(2)?,
                "kind": r.get::<_, Option<String>>(3)?, "who": r.get::<_, Option<String>>(4)?, "place": r.get::<_, Option<String>>(5)?, "text": r.get::<_, String>(6)?,
                "detail": r.get::<_, Option<String>>(7)?, "ref": r.get::<_, Option<String>>(8)? }))).unwrap().filter_map(Result::ok).collect();
            let total: i64 = db.query_row(&format!("SELECT count(*) FROM log{sql}"), params_from_iter(args.iter()), |r| r.get(0)).unwrap_or(0);
            let more = items.len() as i64 > limit;
            return json_res(200, &json!({ "items": items.into_iter().take(limit as usize).collect::<Vec<_>>(), "more": more, "total": total }));
        }
        if p2 == Some("csv") && method == Method::GET {
            let db = st.db();
            let mut stmt = db.prepare(&format!("SELECT t, app, who, place, text, detail FROM log{sql} ORDER BY t DESC, id DESC LIMIT 200000")).unwrap();
            let cell = |v: String| if v.contains(['"', ';', '\n', '\r']) { format!("\"{}\"", v.replace('"', "\"\"")) } else { v };
            let mut out = String::from("\u{feff}Zaman;Uygulama;Kişi;Yer;İşlem;Ayrıntı\r\n");
            let rows = stmt.query_map(params_from_iter(args.iter()), |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, String>(4)?, r.get::<_, Option<String>>(5)?))).unwrap();
            for (t, app, who, place, txt, det) in rows.filter_map(Result::ok) {
                let ts = chrono::DateTime::from_timestamp_millis(t).map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M:%S").to_string()).unwrap_or_default();
                let an = match app.as_str() { "pos" => "POS", "pms" => "PMS", "server" => "Sunucu", x => x }.to_string();
                out.push_str(&[ts, an, who.unwrap_or_default(), place.unwrap_or_default(), txt, det.unwrap_or_default()].into_iter().map(cell).collect::<Vec<_>>().join(";"));
                out.push_str("\r\n");
            }
            let fname = format!("attachment; filename=\"renstek-kayitlar-{}.csv\"", chrono::Utc::now().format("%Y-%m-%d"));
            return res(200, out, "text/csv; charset=utf-8", &[("content-disposition", fname)]);
        }
        if p2 == Some("meta") && method == Method::GET {
            let db = st.db();
            let ls = log_stats(&db);
            let mut stmt = db.prepare("SELECT who, count(*) AS n FROM log WHERE who <> '' GROUP BY who ORDER BY n DESC LIMIT 200").unwrap();
            let people: Vec<String> = stmt.query_map([], |r| r.get(0)).unwrap().filter_map(Result::ok).collect();
            let options: Vec<Value> = RETENTION.iter().map(|(d, n)| json!({ "days": d, "name": n })).collect();
            return json_res(200, &json!({ "count": ls.count, "oldest": ls.oldest, "newest": ls.newest, "retention": retention(&db), "options": options, "people": people }));
        }
        if parts.len() == 2 && method == Method::DELETE {
            let n = st.db().execute("DELETE FROM log", []).unwrap_or(0);
            st.log_changed(json!({ "cleared": n }));
            return json_res(200, &json!({ "deleted": n }));
        }
    }
    if p1 == "settings" {
        if method == Method::GET { return json_res(200, &json!({ "logRetentionDays": retention(&st.db()) })); }
        if method == Method::PUT {
            let Ok(b) = read(body).await else { return json_res(413, &json!({ "error": "Veri çok büyük" })) };
            let Ok(v) = serde_json::from_slice::<Value>(&b) else { return json_res(400, &json!({ "error": "Geçersiz JSON" })) };
            if let Some(d) = v.get("logRetentionDays").filter(|d| !d.is_null()) {
                let ds = js_str(Some(d));
                let Some(days) = RETENTION.iter().map(|x| x.0).find(|x| x.to_string() == ds) else { return json_res(400, &json!({ "error": "Geçersiz saklama süresi" })) };
                set_setting(&st.db(), "logRetentionDays", &json!(days));
            }
            let pruned = prune_log(&st);
            st.log_changed(json!({ "pruned": pruned }));
            return json_res(200, &json!({ "logRetentionDays": retention(&st.db()), "pruned": pruned }));
        }
    }
    if p1 == "setup" {
        if parts.len() == 2 && method == Method::GET { return json_res(200, &setup_json(&setup_info(&st.db()))); }
        if p2 == Some("login") && method == Method::POST {
            if st.too_many(ip) { return json_res(429, &json!({ "error": TOO_MANY })); }
            let b = read(body).await.unwrap_or_default();
            let v: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
            let pass = v.get("pass").and_then(|x| x.as_str()).unwrap_or("");
            let ok = pass_ok(&st, pass).await;
            if ok { st.clear_fails(ip); return json_res(200, &json!({ "ok": true })); }
            st.failed(ip);
            return json_res(401, &json!({ "error": "Yönetici şifresi yanlış" }));
        }
        if p2 == Some("password") && method == Method::POST {
            if let Some(r) = admin_check(&st, ip, &headers).await { return r; }
            let b = read(body).await.unwrap_or_default();
            let v: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
            let Some(pass) = v.get("pass").and_then(|x| x.as_str()).filter(|p| { let n = p.encode_utf16().count(); (4..=200).contains(&n) }) else {
                return json_res(400, &json!({ "error": "Şifre en az 4 karakter olmalı" }));
            };
            let salt = hex::encode(rand::random::<[u8; 16]>());
            let (p2, s2) = (pass.to_string(), salt.clone());
            let hash = hex::encode(tokio::task::spawn_blocking(move || hash_pass(&p2, &s2)).await.unwrap_or_default());
            set_setting(&st.db(), "adminPass", &json!({ "salt": salt, "hash": hash }));
            return json_res(200, &json!({ "ok": true }));
        }
    }
    if p1 == "docs" && parts.len() == 2 && method == Method::GET { return json_res(200, &meta_json(&st.db())); }
    if p1 == "docs" && parts.len() == 3 {
        let key = parts[2].clone();
        if !valid_key(&key) { return json_res(400, &json!({ "error": "Geçersiz anahtar" })); }
        if method == Method::GET {
            return match get_doc(&st.db(), &key) {
                None => json_res(200, &json!({ "key": key, "version": 0, "data": null })),   // henüz kayıt yok
                Some(r) => raw_json(200, format!("{{\"key\":{},\"version\":{},\"updated\":{},\"data\":{}}}", jstr(&r.key), r.version, r.updated, r.data)),
            };
        }
        if key == SETUP_KEY && method != Method::GET { if let Some(r) = admin_check(&st, ip, &headers).await { return r; } }
        if method == Method::PUT {
            let Ok(b) = read(body).await else { return json_res(413, &json!({ "error": "Veri çok büyük" })) };
            #[derive(serde::Deserialize)]
            struct Put<'a> { base: Option<Value>, client: Option<Value>, #[serde(borrow)] data: Option<&'a RawValue> }
            let Ok(put) = serde_json::from_slice::<Put>(&b) else { return json_res(400, &json!({ "error": "Geçersiz JSON" })) };
            let base = js_f(put.base.as_ref()) as i64;
            let client: String = { let c = put.client.as_ref().filter(|c| truthy(Some(c))).map(|c| js_str(Some(c))).unwrap_or_default(); c.chars().take(64).collect() };
            let Some(raw) = put.data.filter(|d| d.get().trim_start().starts_with(['{', '['])) else { return json_res(400, &json!({ "error": "data alanı nesne olmalı" })) };
            let Ok(data) = serde_json::from_str::<Value>(raw.get()) else { return json_res(400, &json!({ "error": "Geçersiz JSON" })) };
            {
                let lic = license::state(&st.db());
                if lic.read_only() {
                    let r = get_doc(&st.db(), &key);
                    return raw_json(402, format!("{{\"error\":{},\"key\":{},\"version\":{},\"data\":{}}}", jstr(&format!("Demo süresi doldu: yeni kayıt girilemez. {}", license::CONTACT)), jstr(&key),
                        r.as_ref().map(|r| r.version).unwrap_or(0), r.as_ref().map(|r| r.data.as_str()).unwrap_or("null")));
                }
                if key == SETUP_KEY && !lic.licensed {
                    if let Some(m) = license::setup_over_limits(&data) { return json_res(402, &json!({ "error": m })); }
                }
            }
            let json_text = data.to_string();
            let now = now_ms();
            let (cur, r, ok) = {
                let db = st.db();
                let cur = get_doc(&db, &key);
                let ok = match &cur {
                    None if base == 0 => db.execute("INSERT INTO docs (key, version, data, updated, client) VALUES (?, 1, ?, ?, ?)", params![key, json_text, now, client]).is_ok(),
                    Some(c) if c.version == base => db.execute("UPDATE docs SET version = version + 1, data = ?, updated = ?, client = ? WHERE key = ? AND version = ?", params![json_text, now, client, key, base]).unwrap_or(0) == 1,
                    _ => false,
                };
                (cur, get_doc(&db, &key), ok)
            };
            if !ok {
                return raw_json(409, format!("{{\"error\":\"Çakışma\",\"key\":{},\"version\":{},\"data\":{}}}", jstr(&key), r.as_ref().map(|r| r.version).unwrap_or(0), r.as_ref().map(|r| r.data.as_str()).unwrap_or("null")));
            }
            let r = r.unwrap();
            st.broadcast("doc", &json!({ "key": key, "version": r.version, "client": client }), None);
            if let Some(c) = &cur { record_activity(&st, &key, &c.data, &data, &client); }
            if key == SETUP_KEY {
                let sum = setup_summary(&data);
                let e = activity::Ev { app: "server".into(), kind: "setup".into(), who: "Yönetici".into(), text: "İşletme kurulumu kaydedildi".into(), detail: sum, ..Default::default() };
                if insert_log(&st.db(), now, &e, &client).is_ok() { st.log_changed(json!({ "added": 1 })); }
                let info = setup_json(&setup_info(&st.db()));
                st.broadcast("setup", &info, None);
            }
            return json_res(200, &json!({ "key": key, "version": r.version, "updated": r.updated }));
        }
        if method == Method::DELETE {
            st.db().execute("DELETE FROM docs WHERE key = ?", [&key]).ok();
            st.broadcast("doc", &json!({ "key": key, "version": 0, "client": "" }), None);
            return json_res(200, &json!({ "key": key, "deleted": true }));
        }
    }
    if p1 == "backup" && method == Method::GET {
        let body = backup_json(&st.db()).unwrap_or_else(|| format!("{{\"app\":\"renstek-server\",\"version\":{},\"created\":{},\"docs\":[]}}", jstr(VERSION), now_ms()));
        let fname = format!("attachment; filename=\"renstek-yedek-{}.json\"", chrono::Utc::now().format("%Y-%m-%d"));
        return res(200, body, JSON_T, &[("content-disposition", fname)]);
    }
    if p1 == "backup" && method == Method::POST {
        let f = backup(&st, true);
        return json_res(200, &json!({ "file": f }));
    }
    json_res(404, &json!({ "error": "Bulunamadı" }))
}

fn log_query(q: &HashMap<String, String>) -> (String, Vec<rusqlite::types::Value>) {
    use rusqlite::types::Value as V;
    let mut wh: Vec<String> = vec![];
    let mut args: Vec<V> = vec![];
    let num = |k: &str| q.get(k).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite() && *v > 0.0);
    if let Some(v) = num("from") { wh.push("t >= ?".into()); args.push(V::Real(v)); }
    if let Some(v) = num("to") { wh.push("t < ?".into()); args.push(V::Real(v)); }
    for k in ["app", "who", "kind"] { if let Some(v) = q.get(k).filter(|v| !v.is_empty()) { wh.push(format!("{k} = ?")); args.push(V::Text(v.clone())); } }
    let qs = tr_lower(q.get("q").map(|x| x.trim()).unwrap_or(""));
    for w in qs.split_whitespace().take(6) {
        wh.push("s LIKE ? ESCAPE '\\'".into());
        let e: String = w.chars().flat_map(|c| if matches!(c, '\\' | '%' | '_') { vec!['\\', c] } else { vec![c] }).collect();
        args.push(V::Text(format!("%{e}%")));
    }
    (if wh.is_empty() { String::new() } else { format!(" WHERE {}", wh.join(" AND ")) }, args)
}

/* ---------- statik dosyalar ---------- */
async fn serve_static(st: &AppState, path: &str, query: Option<&str>) -> Option<Response> {
    let dec = percent_encoding::percent_decode_str(path).decode_utf8_lossy().to_string();
    let parts: Vec<&str> = dec.split('/').filter(|x| !x.is_empty()).collect();
    let app = *parts.first()?;
    let (_, name) = APPS.iter().find(|(id, _)| *id == app)?;
    if path == format!("/{app}") { return Some(redirect(301, &format!("/{app}/{}", query.map(|q| format!("?{q}")).unwrap_or_default()))); }
    let root = st.cfg.apps_dir.join(app);
    if parts[1..].iter().any(|p| p.starts_with('.') || p.contains('\\') || p.contains(':')) { return Some(text(404, "Bulunamadı")); }
    let mut file = root.clone();
    for p in &parts[1..] { file.push(p); }
    if file.is_dir() { file.push("index.html"); }
    match tokio::fs::read(&file).await {
        Ok(b) => Some(res(200, b, mime(&file.to_string_lossy()), &[("cache-control", "no-cache".into())])),
        Err(_) => Some(text(404, format!("{name}: dosya bulunamadı. Uygulama {} klasöründe mi?", root.display()))),
    }
}

async fn handle(State(st): State<S>, ConnectInfo(addr): ConnectInfo<SocketAddr>, req: Request) -> Response {
    let (head, body) = req.into_parts();
    let path = head.uri.path().to_string();
    let qs = head.uri.query().map(|x| x.to_string());
    if path == "/api/apps" { return json_res(200, &home::apps_json(&st)); }
    if path == "/api/license" || path == "/api/license/ping" {
        let lic = license::state(&st.db());
        if head.method == Method::GET { return json_res(200, &license::json(&st, &lic)); }
        if head.method != Method::POST { return json_res(405, &json!({ "error": "Yöntem desteklenmiyor" })); }
        let Ok(b) = axum::body::to_bytes(body, MAX_BODY).await else { return json_res(413, &json!({ "error": "Veri çok büyük" })) };
        let v: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
        if path == "/api/license/ping" {
            let ok = license::ping(&st, &s(&v, "device"), lic.licensed);
            let mut j = license::json(&st, &lic); j["allowed"] = json!(ok);
            return json_res(200, &j);
        }
        if let Some(r) = admin_check(&st, addr.ip(), &head.headers).await { return r; }
        let code = s(&v, "code");
        return match license::verify(&code, &lic.id) {
            Ok(holder) => {
                set_setting(&st.db(), "license", &json!(code.split_whitespace().collect::<String>()));
                let e = activity::Ev { app: "server".into(), kind: "setup".into(), who: "Yönetici".into(), text: format!("Lisans etkinleştirildi: {holder}"), ..Default::default() };
                if insert_log(&st.db(), now_ms(), &e, "lisans").is_ok() { st.log_changed(json!({ "added": 1 })); }
                let lic = license::state(&st.db());
                let j = license::json(&st, &lic);
                st.broadcast("license", &j, None);
                json_res(200, &j)
            }
            Err(e) => json_res(400, &json!({ "error": e })),
        };
    }
    if path == "/api/printers" && head.method == Method::GET {
        return json_res(200, &tokio::task::spawn_blocking(print::list_json).await.unwrap_or(Value::Null));
    }
    if path == "/api/print" && head.method == Method::POST {
        let Ok(b) = axum::body::to_bytes(body, MAX_BODY).await else { return json_res(413, &json!({ "error": "Veri çok büyük" })) };
        let v: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
        let setup: Option<Value> = get_doc(&st.db(), SETUP_KEY).and_then(|d| serde_json::from_str(&d.data).ok());
        return match tokio::task::spawn_blocking(move || print::job(setup.as_ref(), &v)).await.unwrap_or(Err("Yazdırılamadı".into())) {
            Ok(name) => json_res(200, &json!({ "ok": true, "printer": name })),
            Err(e) => json_res(502, &json!({ "error": e })),
        };
    }
    if let Some(rest) = path.strip_prefix("/api/gmp/") { return gmp_api(&st, addr.ip(), &head.method, &head.headers, rest, body).await; }
    if path == "/api/menu" && head.method == Method::GET { return menu_res(&st); }
    if path == "/api/version" { return json_res(200, &update::version_json(&st)); }
    if path == "/api/update" {
        if head.method == Method::POST {
            if let Some(r) = admin_check(&st, addr.ip(), &head.headers).await { return r; }
            return if update::start(st.clone()) { json_res(202, &json!({ "ok": true })) } else { json_res(409, &json!({ "error": "Güncelleme zaten sürüyor" })) };
        }
        let force = qs.as_deref().map(|q| q.split('&').any(|x| x == "check=1")).unwrap_or(false);
        let s2 = st.clone();
        return json_res(200, &tokio::task::spawn_blocking(move || update::status(&s2, force)).await.unwrap_or(Value::Null));
    }
    if let Some(rest) = path.strip_prefix("/api/") {
        let mut parts = vec!["api".to_string()];
        parts.extend(rest.split('/').filter(|x| !x.is_empty()).map(|x| percent_encoding::percent_decode_str(x).decode_utf8_lossy().to_string()));
        return api(st, addr.ip(), head.method, parts, query(qs.as_deref()), head.headers, body).await;
    }
    match path.as_str() {
        "/" | "/index.html" => return home::page(&st, head.headers.get(header::HOST).and_then(|h| h.to_str().ok())),
        "/kurulum" | "/kurulum/" => return res(200, KURULUM_HTML, HTML_T, &[]),
        "/kayitlar" | "/kayitlar/" => return res(200, KAYITLAR_HTML, HTML_T, &[]),
        "/favicon.ico" => return redirect(302, "/assets/icon.svg"),
        _ => {}
    }
    if let Some(name) = path.strip_prefix("/assets/") {
        return match ASSETS.iter().find(|(n, _)| *n == name) {
            Some((n, b)) => res(200, Bytes::from_static(b), mime(n), &[("cache-control", "max-age=86400".into())]),
            None => text(404, "Bulunamadı"),
        };
    }
    if let Some(r) = home::download(&st, &path).await { return r; }
    if let Some(r) = serve_static(&st, &path, qs.as_deref()).await { return r; }
    text(404, "Bulunamadı")
}

/* ---------- QR menü: misafir kapısı ----------
   Misafir telefonları bu porta bağlanır. Buradan yalnızca menü sayfası ve /api/menu açılır; veriler, kurulum ve
   diğer uygulamalar bu porttan görünmez. Misafir Wi-Fi'ından sunucunun sadece bu portuna izin verilir. */
fn menu_res(st: &AppState) -> Response {
    let doc = |k: &str| get_doc(&st.db(), k).and_then(|d| serde_json::from_str::<Value>(&d.data).ok()).unwrap_or(Value::Null);
    let mut m = menu::public(&doc("renstek-pos-v1"), &doc(SETUP_KEY));
    m["port"] = json!(st.cfg.menu_port);
    json_res(200, &m)
}
async fn guest(State(st): State<S>, req: Request) -> Response {
    if req.method() != Method::GET && req.method() != Method::HEAD { return json_res(405, &json!({ "error": "Yöntem desteklenmiyor" })); }
    let path = req.uri().path();
    let qr_page = percent_encoding::percent_decode_str(path).decode_utf8_lossy().to_lowercase().contains("qr.html");
    if path == "/api/menu" { return menu_res(&st); }
    if path == "/" { return redirect(302, "/renstek-menu/"); }
    if (path == "/renstek-menu" || path.starts_with("/renstek-menu/")) && !qr_page {
        if let Some(r) = serve_static(&st, path, req.uri().query()).await { return r; }
    }
    text(404, "Bulunamadı")
}

/* ---------- Ingenico yazarkasa POS ---------- */
async fn gmp_api(st: &S, ip: IpAddr, method: &Method, headers: &HeaderMap, rest: &str, body: Body) -> Response {
    let data = st.cfg.data_dir.clone();
    if *method == Method::GET {
        if rest == "status" { return json_res(200, &gmp::status(&data)); }
        if let Some(id) = rest.strip_prefix("result/") { return json_res(200, &gmp::result(&data, id)); }
        return json_res(404, &json!({ "error": "Bulunamadı" }));
    }
    if *method != Method::POST { return json_res(405, &json!({ "error": "Yöntem desteklenmiyor" })); }
    let Ok(b) = axum::body::to_bytes(body, MAX_BODY).await else { return json_res(413, &json!({ "error": "Veri çok büyük" })) };
    if rest == "dll" {
        if let Some(r) = admin_check(st, ip, headers).await { return r; }
        return match gmp::upload_dll(&data, &b) { Ok(v) => json_res(200, &v), Err(e) => json_res(400, &json!({ "error": e })) };
    }
    let v: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
    let tid = s(&v, "tid");
    // kurulum sayfası kaydedilmemiş ayarla deneyebilir (yönetici); kasa yalnız kayıtlı cihazı kullanır
    let term = if v.get("term").map(|t| t.is_object()).unwrap_or(false) {
        if let Some(r) = admin_check(st, ip, headers).await { return r; }
        Some(v["term"].clone())
    } else {
        let setup: Option<Value> = get_doc(&st.db(), SETUP_KEY).and_then(|d| serde_json::from_str(&d.data).ok());
        gmp::terminal(setup.as_ref(), &tid)
    };
    let Some(term) = term else { return json_res(404, &json!({ "error": "Ingenico cihazı kurulumda bulunamadı" })) };
    let tid = term.get("id").and_then(|x| x.as_str()).unwrap_or(&tid).to_string();
    let r = match rest {
        "test" => tokio::task::spawn_blocking(move || gmp::test(&data, &tid, &term)).await,
        "pair" => {
            if let Some(r) = admin_check(st, ip, headers).await { return r; }
            tokio::task::spawn_blocking(move || gmp::pair(&data, &tid, &term)).await
        }
        "sale" => tokio::task::spawn_blocking(move || gmp::sale(&data, &term, &v)).await,
        _ => return json_res(404, &json!({ "error": "Bulunamadı" })),
    };
    json_res(200, &r.unwrap_or_else(|_| json!({ "ok": false, "unknown": true, "error": "İşlem yarıda kaldı" })))
}

/* ---------- komut satırı ---------- */
fn exe_dir() -> PathBuf { std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_else(|| PathBuf::from(".")) }
fn default_data_dir() -> PathBuf { std::env::var("DATA_DIR").map(PathBuf::from).unwrap_or_else(|_| exe_dir().join("data")) }
fn abs(p: PathBuf) -> PathBuf { std::path::absolute(&p).unwrap_or(p) }

fn cli_reset_pass(dir: Option<String>) {
    let dir = abs(dir.map(PathBuf::from).unwrap_or_else(default_data_dir));
    let file = dir.join("renstek.db");
    if !file.exists() { eprintln!("Veritabanı bulunamadı: {}", file.display()); std::process::exit(1); }
    let db = open_db(&dir).expect("veritabanı açılamadı");
    let n = db.execute("DELETE FROM settings WHERE k = 'adminPass'", []).unwrap_or(0);
    println!("{}", if n > 0 { "Yönetici şifresi silindi. Kurulum sayfasını açıp yeni şifre belirleyin." } else { "Zaten şifre yok." });
}
fn cli_restore(file: Option<String>, dir: Option<String>) {
    let Some(file) = file else { eprintln!("Kullanım: renstek-server restore <yedek.json> [veri klasörü]"); std::process::exit(1) };
    let dir = abs(dir.map(PathBuf::from).unwrap_or_else(default_data_dir));
    let text = std::fs::read_to_string(&file).unwrap_or_else(|e| { eprintln!("Dosya okunamadı: {e}"); std::process::exit(1) });
    let b: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if s(&b, "app") != "renstek-server" || !b.get("docs").map(|d| d.is_array()).unwrap_or(false) { eprintln!("Bu dosya bir Renstek yedeği değil."); std::process::exit(1); }
    let db = open_db(&dir).expect("veritabanı açılamadı");
    for d in arr(&b, "docs") {
        let key = s(d, "key");
        let cur: i64 = db.query_row("SELECT version FROM docs WHERE key = ?", [&key], |r| r.get(0)).optional().ok().flatten().unwrap_or(0);
        // Sürüm numarası ileri alınır ki cihazlar geri yüklenen veriyi yeni sürüm olarak çeksin
        let v = cur.max(f(d, "version") as i64) + 1;
        db.execute("INSERT INTO docs (key, version, data, updated, client) VALUES (?, ?, ?, ?, 'restore') ON CONFLICT(key) DO UPDATE SET version = excluded.version, data = excluded.data, updated = excluded.updated, client = excluded.client",
            params![key, v, d.get("data").cloned().unwrap_or(Value::Null).to_string(), now_ms()]).ok();
        println!("geri yüklendi: {key} (sürüm {v})");
    }
    println!("Tamam. Sunucuyu başlatın (Linux: sudo systemctl start renstek).");
}
fn help() {
    println!("Renstek Server v{VERSION}
Kullanım:
  renstek-server                         sunucuyu başlatır
  renstek-server reset-pass [veri]       yönetici şifresini siler
  renstek-server restore <yedek> [veri]  yedekten geri yükler (önce sunucuyu durdurun)
  renstek-server --version
Ortam değişkenleri: PORT (3000), MENU_PORT (3001, misafirin QR menüsü; 0 = kapalı), HOST (0.0.0.0), APPS_DIR (programın bir üst klasörü), DATA_DIR (programın yanındaki data)");
}

pub fn platform() -> String {
    let os = match std::env::consts::OS { "linux" => "Linux", "windows" => "Windows", "macos" => "macOS", "freebsd" => "FreeBSD", x => x };
    let arch = match std::env::consts::ARCH { "x86_64" => "x64", "aarch64" => "arm64", "arm" => "arm", x => x };
    format!("{os} {arch}")
}
pub fn lan_addresses() -> Vec<String> {
    if_addrs::get_if_addrs().map(|v| v.into_iter().filter(|i| !i.is_loopback()).filter_map(|i| match i.ip() { IpAddr::V4(a) if !a.is_link_local() => Some(a.to_string()), _ => None }).collect()).unwrap_or_default()
}

#[tokio::main]
async fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("reset-pass") => return cli_reset_pass(args.next()),
        Some("restore") => { let f = args.next(); return cli_restore(f, args.next()); }
        Some("-v") | Some("--version") | Some("version") => return println!("{VERSION}"),
        Some("-h") | Some("--help") | Some("help") => return help(),
        Some(x) => { eprintln!("Bilinmeyen komut: {x}"); help(); std::process::exit(1); }
        None => {}
    }
    let cfg = Cfg {
        port: std::env::var("PORT").ok().and_then(|p| p.parse().ok()).filter(|p| *p > 0).unwrap_or(3000),
        menu_port: std::env::var("MENU_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(3001),
        host: std::env::var("HOST").ok().filter(|h| !h.is_empty()).unwrap_or_else(|| "0.0.0.0".into()),
        apps_dir: abs(std::env::var("APPS_DIR").map(PathBuf::from).unwrap_or_else(|_| exe_dir().join(".."))),
        data_dir: abs(default_data_dir()),
    };
    update::init();
    let db = open_db(&cfg.data_dir).unwrap_or_else(|e| { eprintln!("Veritabanı açılamadı ({}): {e}", cfg.data_dir.display()); std::process::exit(1) });
    let st: S = Arc::new(AppState { cfg, db: Mutex::new(db), clients: Mutex::new(Clients::default()), fails: Mutex::new(IndexMap::new()) });

    // saatlik yedek ve kayıt temizliği; 25 sn'de bir canlı bağlantılara ping
    { let st = st.clone(); tokio::spawn(async move { let mut i = tokio::time::interval(std::time::Duration::from_secs(3600)); loop { i.tick().await; backup(&st, false); prune_log(&st); } }); }
    { let st = st.clone(); tokio::spawn(async move { let mut i = tokio::time::interval(std::time::Duration::from_secs(25)); loop { i.tick().await;
        let c = st.clients.lock().unwrap(); for conn in c.list.values() { let _ = conn.tx.send(Bytes::from_static(b": ping\n\n")); } } }); }

    let addr: SocketAddr = format!("{}:{}", st.cfg.host, st.cfg.port).parse().unwrap_or_else(|_| SocketAddr::from(([0, 0, 0, 0], st.cfg.port)));
    // güncellemeden sonra yeniden başlarken eski süreç adresi birkaç saniye tutabilir
    let mut tries = 0;
    let listener = loop {
        match tokio::net::TcpListener::bind(addr).await {
            Ok(l) => break l,
            Err(e) if tries < 20 => { tries += 1; if tries == 1 { eprintln!("{addr} meşgul, bekleniyor… ({e})"); } tokio::time::sleep(std::time::Duration::from_millis(500)).await; }
            Err(e) => { eprintln!("{addr} dinlenemiyor: {e}"); std::process::exit(1) }
        }
    };
    println!("Renstek Server v{VERSION} çalışıyor ({})", platform());
    println!("  Uygulamalar: {}", st.cfg.apps_dir.display());
    println!("  Veriler:     {}", st.cfg.data_dir.display());
    for ip in lan_addresses() { println!("  Adres:       http://{ip}:{}/", st.cfg.port); }
    backup(&st, false);
    prune_log(&st);
    update::spawn_checker(st.clone());

    // menü portu açılamazsa sunucunun kalanı çalışmaya devam eder
    if st.cfg.menu_port > 0 && st.cfg.menu_port != st.cfg.port {
        let router = axum::Router::new().fallback(guest).with_state(st.clone());
        let a = SocketAddr::new(addr.ip(), st.cfg.menu_port);
        tokio::spawn(async move {
            for _ in 0..20 {
                if let Ok(l) = tokio::net::TcpListener::bind(a).await { println!("  QR menü:     port {}", a.port()); axum::serve(l, router).await.ok(); return; }
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            }
            eprintln!("QR menü portu {a} açılamadı; menü yalnızca ana porttan çalışır");
        });
    }

    let app = axum::Router::new().fallback(handle).with_state(st.clone());
    let stop = { let st = st.clone(); async move {
        let ctrl_c = tokio::signal::ctrl_c();
        #[cfg(unix)]
        { let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).unwrap(); tokio::select! { _ = ctrl_c => {}, _ = term.recv() => {} } }
        #[cfg(not(unix))]
        { ctrl_c.await.ok(); }
        backup(&st, true);
        std::process::exit(0);
    } };
    tokio::spawn(stop);
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()).await.ok();
}
