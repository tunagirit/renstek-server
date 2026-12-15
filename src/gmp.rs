//! Ingenico yazarkasa POS (GMP3) bağlantısı.
//!
//! Cihazla Worldline'ın GMPSmartDLL.dll dosyası konuşur. DLL lisanslıdır, programla gelmez:
//! işletme kendi DLL'ini kurulum sayfasından yükler (data/ingenico/dll/GMPSmartDLL.dll).
//! DLL 32 ya da 64 bit olabildiği için çağrılar ayrı bir köprü programında (gmp/ klasörü) yapılır;
//! sunucu, DLL'e uyan köprüyü her cihaz için kendi klasöründe (data/ingenico/t-<id>) çalıştırır ve
//! onunla satır satır JSON konuşur. Her cihazın işlemleri sırayla yapılır.
//!
//! Para güvenliği: aynı ödeme isteği (id) bir kez cihaza gider; sonucu saklanır ve
//! /api/gmp/result/<id> ile tekrar okunur. Ödeme hiçbir koşulda kendiliğinden tekrarlanmaz.
use indexmap::IndexMap;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

const X86: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/gmp-x86.exe"));
const X64: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/gmp-x64.exe"));
const DLL: &str = "GMPSmartDLL.dll";
pub const NO_WIN: &str = "Ingenico yazarkasa bağlantısı için Renstek Server'ın Windows bilgisayarda çalışması gerekir.";

struct Bridge { child: Child, stdin: ChildStdin, rx: Receiver<String>, key: String, next: u64, depts: Option<Vec<(i64, i64, String)>> }
impl Drop for Bridge { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }

type Slot = Arc<Mutex<Option<Bridge>>>;
static SLOTS: LazyLock<Mutex<HashMap<String, Slot>>> = LazyLock::new(Default::default);
static RESULTS: LazyLock<Mutex<Option<IndexMap<String, Value>>>> = LazyLock::new(Default::default);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
fn base(data: &Path) -> PathBuf { data.join("ingenico") }
fn dll_path(data: &Path) -> PathBuf { base(data).join("dll").join(DLL) }
fn test_bridge() -> Option<String> { std::env::var("RENSTEK_GMP_BRIDGE").ok().filter(|x| !x.is_empty()) }
fn supported() -> bool { cfg!(windows) || test_bridge().is_some() }

/// PE başlığından bit sayısı (32 / 64)
pub fn pe_bits(b: &[u8]) -> Option<u32> {
    if b.len() < 0x40 || &b[0..2] != b"MZ" { return None; }
    let off = u32::from_le_bytes(b[0x3c..0x40].try_into().ok()?) as usize;
    if b.len() < off + 6 || &b[off..off + 4] != b"PE\0\0" { return None; }
    match u16::from_le_bytes([b[off + 4], b[off + 5]]) { 0x14c => Some(32), 0x8664 => Some(64), _ => None }
}
fn sha_short(b: &[u8]) -> String { use sha2::Digest; hex::encode(&sha2::Sha256::digest(b)[..6]) }

/* ---------- bağlantı ayarı (GMP.XML) ---------- */
fn xml_esc(s: &str) -> String { s.chars().filter(|c| c.is_ascii_alphanumeric() || ".-_:".contains(*c)).collect() }
pub fn gmp_xml(t: &Value) -> String {
    let tcp = t.get("conn").and_then(|c| c.as_str()) != Some("com");
    let ip = xml_esc(t.get("ip").and_then(|c| c.as_str()).unwrap_or(""));
    let port = t.get("port").and_then(|p| p.as_u64()).filter(|p| *p > 0 && *p < 65536).unwrap_or(7500);
    let com = xml_esc(t.get("com").and_then(|c| c.as_str()).unwrap_or("COM1")).to_uppercase();
    let baud = t.get("baud").and_then(|p| p.as_u64()).unwrap_or(115200);
    format!(r#"<?xml version="1.0" encoding="UTF-8" ?>
<GMP>
	<DLL>
		<IsCheckStructVersion>TRUE</IsCheckStructVersion>
		<LogPath>.\log\</LogPath>
		<LogFileSize>5000000</LogFileSize>
	</DLL>
	<LOG>
		<LogPrintToFileOpen>TRUE</LogPrintToFileOpen>
		<LogGeneralOpen>TRUE</LogGeneralOpen>
		<LogFunctionOpen>TRUE</LogFunctionOpen>
		<LogSecurityOpen>FALSE</LogSecurityOpen>
		<LogCommOpen>FALSE</LogCommOpen>
		<LogExtDevOpen>TRUE</LogExtDevOpen>
		<LogJsonOpen>TRUE</LogJsonOpen>
		<LogJsonDataOpen>FALSE</LogJsonDataOpen>
		<LogGmp3TagsOpen>FALSE</LogGmp3TagsOpen>
		<LogThreadOpen>FALSE</LogThreadOpen>
		<LogPrintSerialNumOpen>FALSE</LogPrintSerialNumOpen>
		<LogPrintDateOpen>TRUE</LogPrintDateOpen>
		<LogPrintTimeOpen>TRUE</LogPrintTimeOpen>
		<LogPrintTypeOpen>TRUE</LogPrintTypeOpen>
		<LogPrintVersionOpen>TRUE</LogPrintVersionOpen>
		<LogPrintSourceFileOpen>FALSE</LogPrintSourceFileOpen>
		<LogPrintSourceLineOpen>FALSE</LogPrintSourceLineOpen>
	</LOG>
	<INTERFACE ID="{id}" DEFAULT="TRUE">
		<RetryCounter>3</RetryCounter>
		<IpRetryCount>3</IpRetryCount>
		<AckTimeOut>3000</AckTimeOut>
		<CommTimeOut>90000</CommTimeOut>
		<InterCharacterTimeOut>100</InterCharacterTimeOut>
		<PortName>\\.\{com}</PortName>
		<BaudRate>{baud}</BaudRate>
		<ByteSize>8</ByteSize>
		<fParity>0</fParity>
		<Parity>0</Parity>
		<StopBit>0</StopBit>
		<IsTcpConnection>{tcp}</IsTcpConnection>
		<IP>{ip}</IP>
		<Port>{port}</Port>
	</INTERFACE>
</GMP>
"#, id = if tcp { "TCP1" } else { "COM1" }, tcp = if tcp { "TRUE" } else { "FALSE" })
}

fn conn_text(t: &Value) -> String {
    if t.get("conn").and_then(|c| c.as_str()) == Some("com") { format!("{}", t.get("com").and_then(|c| c.as_str()).unwrap_or("COM1")) }
    else { format!("{}:{}", t.get("ip").and_then(|c| c.as_str()).unwrap_or(""), t.get("port").and_then(|p| p.as_u64()).unwrap_or(7500)) }
}

/* ---------- köprü ---------- */
fn write_if_changed(p: &Path, b: &[u8]) -> std::io::Result<()> {
    if std::fs::read(p).map(|x| x == b).unwrap_or(false) { return Ok(()); }
    std::fs::write(p, b)
}
fn slot(id: &str) -> Slot { lock(&SLOTS).entry(id.to_string()).or_default().clone() }

fn spawn(data: &Path, tid: &str, t: &Value) -> Result<Bridge, String> {
    let dir = base(data).join(format!("t-{}", tid.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>()));
    std::fs::create_dir_all(dir.join("log")).map_err(|e| format!("Klasör açılamadı: {e}"))?;
    let xml = gmp_xml(t);
    write_if_changed(&dir.join("GMP.XML"), xml.as_bytes()).map_err(|e| format!("GMP.XML yazılamadı: {e}"))?;
    let mut cmd = if let Some(tb) = test_bridge() { Command::new(tb) } else {
        if !cfg!(windows) { return Err(NO_WIN.into()); }
        let dll = std::fs::read(dll_path(data)).map_err(|_| "GMPSmartDLL.dll henüz yüklenmedi (Kurulum → Yazıcı ve POS)".to_string())?;
        let bits = pe_bits(&dll).ok_or("Yüklenen dosya geçerli bir DLL değil")?;
        let exe = if bits == 32 { X86 } else { X64 };
        if exe.is_empty() { return Err("Bu Renstek Server sürümünde Ingenico köprüsü yok. Sunucuyu güncelleyin.".into()); }
        write_if_changed(&dir.join(DLL), &dll).map_err(|e| format!("DLL kopyalanamadı: {e}"))?;
        write_if_changed(&dir.join("renstek-gmp.exe"), exe).map_err(|e| format!("Köprü yazılamadı: {e}"))?;
        Command::new(dir.join("renstek-gmp.exe"))
    };
    cmd.current_dir(&dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; cmd.creation_flags(0x0800_0000); }
    let mut child = cmd.spawn().map_err(|e| format!("Ingenico köprüsü başlatılamadı: {e}"))?;
    let stdin = child.stdin.take().unwrap();
    let out = child.stdout.take().unwrap();
    let (tx, rx) = channel();
    std::thread::spawn(move || { for l in BufReader::new(out).lines() { let Ok(l) = l else { break }; if tx.send(l).is_err() { break; } } });
    let b = Bridge { child, stdin, rx, key: xml, next: 1, depts: None };
    match b.rx.recv_timeout(Duration::from_secs(20)) {
        Ok(l) => {
            let v: Value = serde_json::from_str(&l).unwrap_or(Value::Null);
            if v["ready"] == true { Ok(b) } else { Err(v["error"].as_str().unwrap_or("Ingenico köprüsü açılamadı").to_string()) }
        }
        Err(_) => Err("Ingenico köprüsü açılamadı".into()),
    }
}

fn ask(b: &mut Bridge, mut req: Value, secs: u64) -> Result<Value, String> {
    let id = b.next; b.next += 1;
    req["id"] = json!(id);
    writeln!(b.stdin, "{req}").and_then(|_| b.stdin.flush()).map_err(|_| "Ingenico köprüsü kapandı".to_string())?;
    let end = std::time::Instant::now() + Duration::from_secs(secs);
    loop {
        let left = end.saturating_duration_since(std::time::Instant::now());
        match b.rx.recv_timeout(left) {
            Ok(l) => { let v: Value = serde_json::from_str(&l).unwrap_or(Value::Null); if v["id"] == json!(id) { return Ok(v); } }
            Err(RecvTimeoutError::Timeout) => return Err("Yazarkasa cevap vermedi".into()),
            Err(RecvTimeoutError::Disconnected) => return Err("Ingenico köprüsü kapandı".into()),
        }
    }
}

/// Cihazla tek işlem: köprüyü gerekirse açar; işlemler cihaz başına sırayla yapılır
fn with<R>(data: &Path, tid: &str, t: &Value, f: impl FnOnce(&mut Bridge) -> Result<R, String>) -> Result<R, String> {
    if !supported() { return Err(NO_WIN.into()); }
    let s = slot(tid);
    let mut g = lock(&s);
    let fresh = match g.as_mut() { Some(b) => b.key != gmp_xml(t) || !matches!(b.child.try_wait(), Ok(None)), None => true };
    if fresh { *g = None; *g = Some(spawn(data, tid, t)?); }
    let r = f(g.as_mut().unwrap());
    // köprü kapanmış ya da takılmışsa bir dahaki işlemde yeniden açılır
    if let Err(e) = &r { if e.contains("köprüsü kapandı") || e.contains("cevap vermedi") { *g = None; } }
    r
}

pub fn stop_all() { for s in lock(&SLOTS).values() { *lock(s) = None; } }

/* ---------- sonuç kaydı ---------- */
fn results_file(data: &Path) -> PathBuf { base(data).join("odemeler.json") }
fn results<R>(data: &Path, f: impl FnOnce(&mut IndexMap<String, Value>) -> R) -> R {
    let mut g = lock(&RESULTS);
    let m = g.get_or_insert_with(|| std::fs::read(results_file(data)).ok().and_then(|b| serde_json::from_slice::<serde_json::Map<String, Value>>(&b).ok()).map(|m| m.into_iter().collect()).unwrap_or_default());
    f(m)
}
fn save_result(data: &Path, id: &str, v: Value) {
    results(data, |m| {
        m.shift_remove(id); m.insert(id.to_string(), v);
        while m.len() > 300 { m.shift_remove_index(0); }
        let _ = std::fs::create_dir_all(base(data));
        let _ = std::fs::write(results_file(data), serde_json::to_vec(&m.iter().map(|(k, v)| (k.clone(), v.clone())).collect::<serde_json::Map<String, Value>>()).unwrap_or_default());
    });
}
pub fn result(data: &Path, id: &str) -> Value { results(data, |m| m.get(id).cloned()).unwrap_or(json!({ "missing": true })) }

/* ---------- işlemler ---------- */
pub fn terminal(setup: Option<&Value>, tid: &str) -> Option<Value> {
    setup?.get("terminals")?.as_array()?.iter().find(|t| t.get("id").and_then(|x| x.as_str()) == Some(tid) && t.get("kind").and_then(|x| x.as_str()) == Some("ingenico")).cloned()
}

pub fn status(data: &Path) -> Value {
    let dll = std::fs::read(dll_path(data)).ok();
    json!({
        "windows": cfg!(windows), "supported": supported(), "bridges": { "x86": !X86.is_empty(), "x64": !X64.is_empty() },
        "dll": dll.as_ref().map(|b| json!({ "bits": pe_bits(b), "size": b.len(), "sha": sha_short(b) })),
    })
}

pub fn upload_dll(data: &Path, b: &[u8]) -> Result<Value, String> {
    let bits = pe_bits(b).ok_or("Bu dosya bir Windows DLL'i değil")?;
    if !b.windows(9).any(|w| w == b"FP3_Start") { return Err("Bu dosya GMPSmartDLL değil (Ingenico işlevleri bulunamadı)".into()); }
    stop_all();
    let p = dll_path(data);
    std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&p, b).map_err(|e| format!("Kaydedilemedi: {e}"))?;
    Ok(json!({ "ok": true, "bits": bits, "size": b.len(), "sha": sha_short(b) }))
}

fn depts(b: &mut Bridge) -> Result<Vec<(i64, i64, String)>, String> {
    if let Some(d) = &b.depts { return Ok(d.clone()); }
    let r = ask(b, json!({ "op": "depts" }), 60)?;
    if r["ok"] != true { return Err(r["error"].as_str().unwrap_or("Departmanlar okunamadı").to_string()); }
    let d: Vec<(i64, i64, String)> = r["depts"].as_array().map(|a| a.iter().filter_map(|x| Some((x["i"].as_i64()?, x["rate"].as_i64()?, x["name"].as_str().unwrap_or("").to_string()))).collect()).unwrap_or_default();
    b.depts = Some(d.clone());
    Ok(d)
}

/// Bağlantı denemesi: cihaz cevap veriyor mu, eşleşmiş mi, departmanlar
pub fn test(data: &Path, tid: &str, t: &Value) -> Value {
    let r = with(data, tid, t, |b| {
        let e = ask(b, json!({ "op": "echo" }), 60)?;
        if e["ok"] != true { return Ok(e); }
        b.depts = None;
        let d = if e["paired"] == true { depts(b).ok() } else { None };
        Ok(json!({ "ok": true, "paired": e["paired"], "depts": d.map(|d| d.into_iter().map(|(i, r, n)| json!({ "i": i, "rate": r, "name": n })).collect::<Vec<_>>()) }))
    });
    r.unwrap_or_else(|e| json!({ "ok": false, "error": e })).tap(|v| { v["conn"] = json!(conn_text(t)); })
}

pub fn pair(data: &Path, tid: &str, t: &Value) -> Value {
    let now = chrono::Local::now();
    with(data, tid, t, |b| {
        b.depts = None;
        ask(b, json!({ "op": "pair", "date": now.format("%Y%m%d").to_string(), "time": now.format("%H%M%S").to_string(), "brand": "RENSTEK", "model": "RENSTEK POS" }), 120)
    }).unwrap_or_else(|e| json!({ "ok": false, "error": e }))
}

/// Satış: satırlardaki KDV oranı cihazdaki departmana eşlenir, köprü fişi açıp ödemeyi alır
pub fn sale(data: &Path, t: &Value, req: &Value) -> Value {
    let id = req["id"].as_str().unwrap_or("").to_string();
    let tid = t["id"].as_str().unwrap_or("").to_string();
    if id.is_empty() { return json!({ "ok": false, "error": "Ödeme isteği numarası yok" }); }
    // aynı istek ikinci kez cihaza gitmez
    let prev = results(data, |m| m.get(&id).cloned());
    if let Some(p) = prev { return p; }
    save_result(data, &id, json!({ "pending": true, "at": crate::util::now_ms() }));
    let r = with(data, &tid, t, |b| {
        let d = match depts(b) { Ok(d) => d, Err(e) => return Ok(json!({ "ok": false, "error": e })) };
        let mut lines = vec![];
        for l in req["lines"].as_array().cloned().unwrap_or_default() {
            let vat = l["vat"].as_f64().unwrap_or(0.0);
            let bp = (vat * 100.0).round() as i64;
            let Some(dep) = d.iter().find(|x| x.1 == bp) else {
                return Ok(json!({ "ok": false, "error": format!("Yazarkasada %{} KDV'li departman yok. Cihazın departman ayarını ya da üründeki KDV oranını kontrol edin.", vat) }));
            };
            lines.push(json!({ "name": l["name"], "unit": l["unit"], "qty": l["qty"], "dept": dep.0, "disc": l["disc"] }));
        }
        ask(b, json!({ "op": "sale", "lines": lines, "total": req["total"], "card": req["card"], "cash": req["cash"], "method": req["method"] }), 900)
    });
    let mut v = r.unwrap_or_else(|e| {
        // köprü cevap vermediyse ödeme alınmış olabilir: kesin sonuç bilinmez
        if e.contains("cevap vermedi") || e.contains("kapandı") { json!({ "ok": false, "unknown": true, "error": format!("{e}. Ödemenin alınıp alınmadığını yazarkasa ekranından kontrol edin.") }) }
        else { json!({ "ok": false, "error": e }) }
    });
    if let Some(o) = v.as_object_mut() { o.remove("id"); }
    v["at"] = json!(crate::util::now_ms());
    save_result(data, &id, v.clone());
    v
}

trait Tap { fn tap(self, f: impl FnOnce(&mut Self)) -> Self; }
impl Tap for Value { fn tap(mut self, f: impl FnOnce(&mut Self)) -> Self { f(&mut self); self } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn xml_and_pe() {
        let x = gmp_xml(&json!({ "conn": "tcp", "ip": "192.168.1.50", "port": 7500 }));
        assert!(x.contains("<IP>192.168.1.50</IP>") && x.contains("<IsTcpConnection>TRUE</IsTcpConnection>"));
        let x = gmp_xml(&json!({ "conn": "com", "com": "com4<x>" }));
        assert!(x.contains(r"<PortName>\\.\COM4X</PortName>") && x.contains("FALSE"));
        let mut pe = vec![0u8; 0x100];
        pe[0..2].copy_from_slice(b"MZ"); pe[0x3c] = 0x80; pe[0x80..0x84].copy_from_slice(b"PE\0\0"); pe[0x84] = 0x4c; pe[0x85] = 0x01;
        assert_eq!(pe_bits(&pe), Some(32));
        assert_eq!(pe_bits(b"hello"), None);
    }
}
