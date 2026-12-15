//! Lisans ve demo sürümü.
//! GitHub'dan kurulan sunucu demo olarak çalışır: 30 gün, en fazla 10 oda · 5 masa · 3 personel · 2 cihaz,
//! ekranlarda ve belgelerde "DEMO", yedek ve dışa aktarma kapalı. Satın alan işletmeye Renstek, bu sunucunun
//! kimliğine bağlı bir lisans kodu verir (Ed25519 imzalı; kod yalnızca o sunucuda geçerlidir).
//! Süre dolunca veriler silinmez: görüntülenebilir, yeni kayıt girilemez.
use crate::*;
use base64::Engine;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use std::sync::LazyLock;

/// Renstek lisans imzasını doğrulayan açık anahtar (gizli anahtar yalnızca lisans üreticisinde)
const PUBLIC_KEY: &str = "b0daa999bab97b233a7cf1f57d3bfccb232193a71420ec416a6fa6550c79a81a";
pub const DEMO_DAYS: i64 = 30;
pub const MAX_ROOMS: usize = 10;
pub const MAX_TABLES: usize = 5;
pub const MAX_STAFF: usize = 3;
pub const MAX_DEVICES: usize = 2;
pub const CONTACT: &str = "Tam sürüm için Renstek ile iletişime geçin.";
const DAY_MS: i64 = 86_400_000;

pub struct Lic { pub licensed: bool, pub holder: String, pub id: String, pub start: i64, pub left: i64, pub expired: bool }

/// Sunucu kimliği: ilk açılışta üretilir (ör. K7QF-2MXA-9TRB); lisans bu kimliğe bağlanır
pub fn server_id(db: &Connection) -> String {
    if let Some(v) = get_setting(db, "serverId").and_then(|v| v.as_str().map(|s| s.to_string())) { return v; }
    const A: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    use rand::Rng;
    let mut r = rand::thread_rng();
    let s: String = (0..12).map(|i| { let c = A[r.gen_range(0..A.len())] as char; if i > 0 && i % 4 == 0 { format!("-{c}") } else { c.to_string() } }).collect();
    set_setting(db, "serverId", &json!(s));
    s
}
fn demo_start(db: &Connection) -> i64 {
    if let Some(v) = get_setting(db, "demoStart").and_then(|v| v.as_i64()) { return v; }
    let now = now_ms();
    set_setting(db, "demoStart", &json!(now));
    now
}

/// Lisans kodunu doğrular: RNSTK-<veri>.<imza>; veri {"id": sunucu kimliği, "n": işletme, "t": verildiği an, "exp": bitiş (0 = süresiz)}
pub fn verify(code: &str, id: &str) -> Result<String, String> {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    let body = code.strip_prefix("RNSTK-").ok_or("Lisans kodu RNSTK- ile başlamalı")?;
    let (p, s) = body.split_once('.').ok_or("Lisans kodu eksik")?;
    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let payload = b64.decode(p).map_err(|_| "Lisans kodu bozuk")?;
    let sig = b64.decode(s).map_err(|_| "Lisans kodu bozuk")?;
    let key: [u8; 32] = hex::decode(PUBLIC_KEY).ok().and_then(|k| k.try_into().ok()).ok_or("anahtar")?;
    let sig: [u8; 64] = sig.try_into().map_err(|_| "Lisans kodu bozuk")?;
    VerifyingKey::from_bytes(&key).map_err(|_| "anahtar")?.verify(&payload, &Signature::from_bytes(&sig)).map_err(|_| "Lisans kodu geçersiz")?;
    let v: Value = serde_json::from_slice(&payload).map_err(|_| "Lisans kodu bozuk")?;
    if s_of(&v, "id") != id { return Err(format!("Bu lisans başka bir sunucu için verilmiş ({}). Bu sunucunun kimliği: {id}", s_of(&v, "id"))); }
    let exp = v.get("exp").and_then(|x| x.as_i64()).unwrap_or(0);
    if exp > 0 && exp < now_ms() { return Err("Lisansın süresi dolmuş".into()); }
    Ok(s_of(&v, "n"))
}
fn s_of(v: &Value, k: &str) -> String { v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string() }

pub fn state(db: &Connection) -> Lic {
    let id = server_id(db);
    let start = demo_start(db);
    let holder = get_setting(db, "license").and_then(|c| c.as_str().map(|s| s.to_string())).and_then(|c| verify(&c, &id).ok());
    let left = ((start + DEMO_DAYS * DAY_MS - now_ms()) as f64 / DAY_MS as f64).ceil() as i64;
    Lic { licensed: holder.is_some(), holder: holder.unwrap_or_default(), id, start, left: left.max(0), expired: left <= 0 }
}
impl Lic {
    /// demo süresi dolduysa (lisans yoksa) yeni kayıt girilemez
    pub fn read_only(&self) -> bool { !self.licensed && self.expired }
}

pub fn json(st: &AppState, l: &Lic) -> Value {
    json!({
        "licensed": l.licensed, "holder": l.holder, "id": l.id,
        "demo": if l.licensed { Value::Null } else { json!({ "days": DEMO_DAYS, "left": l.left, "expired": l.expired, "start": l.start }) },
        "limits": if l.licensed { Value::Null } else { json!({ "rooms": MAX_ROOMS, "tables": MAX_TABLES, "staff": MAX_STAFF, "devices": MAX_DEVICES }) },
        "contact": CONTACT, "devices": active_devices(st).len()
    })
}

/* ---------- bağlı cihaz sınırı: uygulamalar dakikada bir "buradayım" der ---------- */
static DEVICES: LazyLock<Mutex<IndexMap<String, (i64, i64)>>> = LazyLock::new(|| Mutex::new(IndexMap::new()));
const ACTIVE_MS: i64 = 3 * 60_000;
fn active_devices(_st: &AppState) -> Vec<String> {
    let now = now_ms();
    let mut d = DEVICES.lock().unwrap();
    d.retain(|_, (_, seen)| now - *seen < ACTIVE_MS);
    let mut v: Vec<(String, i64)> = d.iter().map(|(k, (first, _))| (k.clone(), *first)).collect();
    v.sort_by_key(|x| x.1);
    v.into_iter().map(|x| x.0).collect()
}
/// Bu cihaz bağlanabilir mi? Demo sürümde ilk bağlanan 2 cihaz (son 3 dakikada etkin olanlar) çalışır.
pub fn ping(st: &AppState, device: &str, licensed: bool) -> bool {
    let device: String = device.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(64).collect();
    if device.is_empty() { return licensed; }
    let now = now_ms();
    {
        let mut d = DEVICES.lock().unwrap();
        let e = d.entry(device.clone()).or_insert((now, now));
        if now - e.1 >= ACTIVE_MS { e.0 = now; }
        e.1 = now;
        if d.len() > 500 { d.shift_remove_index(0); }
    }
    licensed || active_devices(st).iter().take(MAX_DEVICES).any(|x| *x == device)
}

/// Demo sürümde kurulumun sınırları aşıp aşmadığı (aşıyorsa açıklama)
pub fn setup_over_limits(data: &Value) -> Option<String> {
    let rooms: usize = arr(data, "floors").iter().map(|f| f.get("rooms").and_then(|r| r.as_object()).map(|r| r.len()).unwrap_or(0)).sum();
    let tables: usize = arr(data, "outlets").iter().flat_map(|o| arr(o, "areas")).map(|a| a.get("cnt").and_then(|c| c.as_f64()).unwrap_or(0.0).clamp(0.0, 200.0) as usize).sum();
    let named = |k: &str| arr(data, k).iter().filter(|p| !s_of(p, "n").trim().is_empty()).count();
    let mut out = vec![];
    if rooms > MAX_ROOMS { out.push(format!("en fazla {MAX_ROOMS} oda (kurulumda {rooms})")); }
    if tables > MAX_TABLES { out.push(format!("en fazla {MAX_TABLES} masa (kurulumda {tables})")); }
    if named("staff") > MAX_STAFF { out.push(format!("en fazla {MAX_STAFF} garson")); }
    if named("hstaff") > MAX_STAFF { out.push(format!("en fazla {MAX_STAFF} otel personeli")); }
    if out.is_empty() { None } else { Some(format!("Demo sürümde {}. {CONTACT}", out.join(", "))) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_bad_codes() {
        assert!(verify("RNSTK-abc.def", "AAAA-BBBB-CCCC").is_err());
        assert!(verify("hello", "AAAA-BBBB-CCCC").is_err());
        let d = json!({ "floors": [{ "rooms": { "101": {}, "102": {} } }], "outlets": [{ "areas": [{ "cnt": 6 }] }], "staff": [{ "n": "A" }] });
        assert!(setup_over_limits(&d).unwrap().contains("5 masa"));
    }
}
