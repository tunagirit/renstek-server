//! Fiş yazıcıları: uygulamalardan gelen satırları ESC/POS komutlarına çevirip
//! ağ yazıcısına (TCP 9100) ya da bu bilgisayara bağlı (USB) yazıcıya gönderir.
//! Yazıcılar kurulum sayfasında tanımlanır (renstek-setup-v1 → printers).
use serde_json::{json, Value};
use std::io::Write;
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use crate::util::*;

/// Kurulumdaki yazıcı kaydı
#[derive(Clone, Debug, Default)]
pub struct Printer { pub id: String, pub name: String, pub kind: String, pub ip: String, pub port: u16, pub os: String, pub width: u32, pub cp: u8 }

impl Printer {
    pub fn from(v: &Value) -> Printer {
        let port = js_f(v.get("port")) as u16;
        let cp = v.get("cp").and_then(|c| c.as_u64()).filter(|c| *c < 256).unwrap_or(13) as u8;
        Printer {
            id: js_str(v.get("id")), name: js_str(v.get("n")), kind: js_str(v.get("kind")),
            ip: js_str(v.get("ip")).trim().to_string(), port: if port == 0 { 9100 } else { port },
            os: js_str(v.get("os")), width: if js_f(v.get("w")) as u32 == 58 { 58 } else { 80 }, cp,
        }
    }
    pub fn cols(&self) -> usize { if self.width == 58 { 32 } else { 48 } }
}

/// Kurulumdaki yazıcılar
pub fn printers(setup: Option<&Value>) -> Vec<Printer> {
    setup.and_then(|s| s.get("printers")).and_then(|p| p.as_array()).map(|a| a.iter().map(Printer::from).collect()).unwrap_or_default()
}

/* ---------- metin → CP857 (Türkçe) ---------- */
fn cp857(s: &str) -> Vec<u8> {
    let mut o = Vec::with_capacity(s.len());
    for ch in s.chars() {
        let b: &[u8] = match ch {
            'Ç' => &[0x80], 'ü' => &[0x81], 'é' => &[0x82], 'â' => &[0x83], 'ä' => &[0x84], 'à' => &[0x85], 'ç' => &[0x87], 'ê' => &[0x88],
            'ë' => &[0x89], 'è' => &[0x8A], 'ï' => &[0x8B], 'î' => &[0x8C], 'ı' => &[0x8D], 'Ä' => &[0x8E], 'É' => &[0x90], 'ô' => &[0x93],
            'ö' => &[0x94], 'ò' => &[0x95], 'û' => &[0x96], 'ù' => &[0x97], 'İ' => &[0x98], 'Ö' => &[0x99], 'Ü' => &[0x9A], 'Ş' => &[0x9E],
            'ş' => &[0x9F], 'á' => &[0xA0], 'í' => &[0xA1], 'ó' => &[0xA2], 'ú' => &[0xA3], 'ñ' => &[0xA4], 'Ñ' => &[0xA5], 'Ğ' => &[0xA6],
            'ğ' => &[0xA7], '«' => &[0xAE], '»' => &[0xAF], 'Â' => &[0xB6], 'Î' => &[0xD7], 'Û' => &[0xEA],
            '₺' => b"TL", '×' | '✕' | '✗' => b"x", '·' | '•' => b"-", '—' | '–' => b"-", '’' | '‘' => b"'", '“' | '”' => b"\"", '…' => b"...",
            '\u{a0}' => b" ", '✓' | '✔' => b"+", '★' => b"*",
            c if c.is_ascii() && !c.is_ascii_control() => { o.push(c as u8); continue; }
            _ => b"?",
        };
        o.extend_from_slice(b);
    }
    o
}

/* ---------- satır düzeni ---------- */
/// Bir satır: {l: sol metin, r: sağ metin, a: "c"|"r"|"l", b: kalın, big: büyük, hr: çizgi, feed: boş satır}
fn wrap(s: &str, w: usize) -> Vec<String> {
    let mut out = vec![]; let mut cur = String::new();
    for word in s.split_whitespace() {
        let (wl, cl) = (word.chars().count(), cur.chars().count());
        if cl > 0 && cl + 1 + wl > w { out.push(std::mem::take(&mut cur)); }
        if wl > w {   // tek kelime satırdan uzun: böl
            let cs: Vec<char> = word.chars().collect();
            for ch in cs.chunks(w) { if !cur.is_empty() { out.push(std::mem::take(&mut cur)); } cur = ch.iter().collect(); }
            continue;
        }
        if !cur.is_empty() { cur.push(' '); }
        cur.push_str(word);
    }
    if !cur.is_empty() || out.is_empty() { out.push(cur); }
    out
}
fn pad(n: usize) -> String { " ".repeat(n) }

/// Satırları ESC/POS baytlarına çevirir.
pub fn render(lines: &[Value], p: &Printer, cut: bool, drawer: bool) -> Vec<u8> {
    let cols = p.cols();
    let mut o: Vec<u8> = vec![0x1B, 0x40, 0x1B, 0x74, p.cp];   // başlat · kod sayfası (13 = PC857 Türkçe)
    for ln in lines {
        if truthy(ln.get("hr")) { o.extend(b"\x1B\x61\x00"); o.extend("-".repeat(cols).bytes()); o.push(b'\n'); continue; }
        let feed = js_f(ln.get("feed")) as usize;
        if feed > 0 { o.extend(std::iter::repeat(b'\n').take(feed.min(10))); continue; }
        let big = truthy(ln.get("big"));
        let bold = truthy(ln.get("b")) || big;
        let w = if big { cols / 2 } else { cols };
        let l = js_str(ln.get("l")).replace(['\n', '\r', '\t'], " ");
        let r = js_str(ln.get("r")).replace(['\n', '\r', '\t'], " ");
        let a = js_str(ln.get("a"));
        o.extend([0x1D, 0x21, if big { 0x11 } else { 0x00 }, 0x1B, 0x45, bold as u8]);
        let rows: Vec<String> = if !r.is_empty() {
            let rl = r.chars().count();
            let mut ls = wrap(&l, w.saturating_sub(rl + 1).max(8));
            let last = ls.pop().unwrap_or_default();
            let ll = last.chars().count();
            let mut v: Vec<String> = ls;
            if ll + 1 + rl <= w { v.push(format!("{last}{}{r}", pad(w - ll - rl))); } else { v.push(last); v.push(format!("{}{r}", pad(w.saturating_sub(rl)))); }
            v
        } else { wrap(&l, w) };
        let al = match a.as_str() { "c" => 1u8, "r" => 2, _ => 0 };
        o.extend([0x1B, 0x61, if r.is_empty() { al } else { 0 }]);
        for row in rows { o.extend(cp857(&row)); o.push(b'\n'); }
    }
    o.extend([0x1D, 0x21, 0x00, 0x1B, 0x45, 0x00, 0x1B, 0x61, 0x00]);
    if drawer { o.extend([0x1B, 0x70, 0x00, 0x19, 0xFA]); }   // para çekmecesini aç
    if cut { o.extend(b"\n\n\n\n"); o.extend([0x1D, 0x56, 0x42, 0x00]); }   // kağıdı ilerlet ve kes
    o
}

/* ---------- gönderme ---------- */
pub fn send(p: &Printer, data: &[u8]) -> Result<(), String> {
    match p.kind.as_str() {
        "net" => {
            if p.ip.is_empty() { return Err(format!("{}: IP adresi girilmemiş", p.name)); }
            let addr = (p.ip.as_str(), p.port).to_socket_addrs().map_err(|_| format!("{}: adres geçersiz ({})", p.name, p.ip))?
                .next().ok_or_else(|| format!("{}: adres bulunamadı", p.name))?;
            let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(4))
                .map_err(|_| format!("{} yazıcısına bağlanılamadı ({}:{}). Yazıcı açık ve ağa bağlı mı?", p.name, p.ip, p.port))?;
            s.set_write_timeout(Some(Duration::from_secs(8))).ok();
            s.write_all(data).and_then(|_| s.flush()).map_err(|e| format!("{}: gönderilemedi ({e})", p.name))?;
            let _ = s.shutdown(std::net::Shutdown::Write);
            Ok(())
        }
        "os" => {
            if p.os.is_empty() { return Err(format!("{}: bilgisayardaki yazıcı seçilmemiş", p.name)); }
            os_print(&p.os, data).map_err(|e| format!("{}: {e}", p.name))
        }
        _ => Err(format!("{}: bağlantı türü bilinmiyor", p.name)),
    }
}

/// Bu bilgisayarda kurulu yazıcıların adları
pub fn os_list() -> Vec<String> {
    #[cfg(windows)]
    {
        let ps = crate::update::cmd("powershell").args(["-NoProfile", "-Command", "Get-Printer | Select-Object -ExpandProperty Name"]).output();
        let mut v: Vec<String> = ps.ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()).unwrap_or_default();
        if v.is_empty() {
            if let Ok(o) = crate::update::cmd("wmic").args(["printer", "get", "name"]).output() {
                v = String::from_utf8_lossy(&o.stdout).lines().skip(1).map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
            }
        }
        v
    }
    #[cfg(not(windows))]
    {
        let run = |a: &[&str]| crate::update::cmd("lpstat").args(a).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).to_string());
        if let Some(s) = run(&["-e"]) { let v: Vec<String> = s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect(); if !v.is_empty() { return v; } }
        run(&["-a"]).map(|s| s.lines().filter_map(|l| l.split_whitespace().next().map(|x| x.to_string())).collect()).unwrap_or_default()
    }
}

#[cfg(not(windows))]
fn os_print(name: &str, data: &[u8]) -> Result<(), String> {
    use std::process::Stdio;
    let mut c = crate::update::cmd("lp").args(["-d", name, "-o", "raw", "-t", "Renstek"]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped())
        .spawn().map_err(|_| "Yazdırma sistemi (CUPS) bulunamadı".to_string())?;
    c.stdin.take().unwrap().write_all(data).map_err(|e| e.to_string())?;
    let o = c.wait_with_output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
}

#[cfg(windows)]
fn os_print(name: &str, data: &[u8]) -> Result<(), String> {
    use std::ffi::c_void;
    #[repr(C)]
    struct DocInfo1 { name: *const u16, out: *const u16, dtype: *const u16 }
    #[link(name = "winspool")]
    extern "system" {
        fn OpenPrinterW(name: *const u16, h: *mut *mut c_void, def: *const c_void) -> i32;
        fn ClosePrinter(h: *mut c_void) -> i32;
        fn StartDocPrinterW(h: *mut c_void, level: u32, info: *const DocInfo1) -> u32;
        fn EndDocPrinter(h: *mut c_void) -> i32;
        fn StartPagePrinter(h: *mut c_void) -> i32;
        fn EndPagePrinter(h: *mut c_void) -> i32;
        fn WritePrinter(h: *mut c_void, buf: *const c_void, n: u32, written: *mut u32) -> i32;
    }
    let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (pn, dn, dt) = (w(name), w("Renstek"), w("RAW"));
    unsafe {
        let mut h: *mut c_void = std::ptr::null_mut();
        if OpenPrinterW(pn.as_ptr(), &mut h, std::ptr::null()) == 0 { return Err("Yazıcı bulunamadı: ".to_string() + name); }
        let info = DocInfo1 { name: dn.as_ptr(), out: std::ptr::null(), dtype: dt.as_ptr() };
        let mut ok = StartDocPrinterW(h, 1, &info) != 0;
        if ok {
            ok = StartPagePrinter(h) != 0;
            let mut n = 0u32;
            if ok { ok = WritePrinter(h, data.as_ptr() as *const c_void, data.len() as u32, &mut n) != 0 && n as usize == data.len(); EndPagePrinter(h); }
            EndDocPrinter(h);
        }
        ClosePrinter(h);
        if ok { Ok(()) } else { Err("Yazıcıya gönderilemedi".into()) }
    }
}

/// POST /api/print gövdesi: {printer: id | cfg: {...}, lines: [...], cut, drawer, copies}
pub fn job(setup: Option<&Value>, b: &Value) -> Result<String, String> {
    let p = if let Some(c) = b.get("cfg").filter(|c| c.is_object()) { Printer::from(c) } else {
        let id = js_str(b.get("printer"));
        printers(setup).into_iter().find(|p| p.id == id).ok_or("Yazıcı kurulumda bulunamadı")?
    };
    let lines = b.get("lines").and_then(|l| l.as_array()).cloned().unwrap_or_default();
    if lines.len() > 2000 { return Err("Fiş çok uzun".into()); }
    let copies = (js_f(b.get("copies")) as usize).clamp(1, 5);
    let one = render(&lines, &p, b.get("cut").map(|c| truthy(Some(c))).unwrap_or(true), truthy(b.get("drawer")));
    let data: Vec<u8> = (0..copies).flat_map(|_| one.clone()).collect();
    send(&p, &data)?;
    Ok(p.name)
}
pub fn list_json() -> Value { json!({ "os": os_list() }) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn turkce_ve_duzen() {
        assert_eq!(cp857("Çiğ Şiş ı İ ₺"), vec![0x80, b'i', 0xA7, b' ', 0x9E, b'i', 0x9F, b' ', 0x8D, b' ', 0x98, b' ', b'T', b'L']);
        let p = Printer { width: 58, cp: 13, ..Default::default() };
        let out = render(&[json!({ "l": "2 x Adana kebap", "r": "640,00 TL" })], &p, false, false);
        let s = String::from_utf8_lossy(&out);
        assert!(s.contains("2 x Adana kebap"), "{s}");
        let row = s.lines().find(|l| l.contains("kebap")).unwrap();
        assert!(row.ends_with("640,00 TL"));
        assert_eq!(wrap("bir iki üç dört beş", 8), vec!["bir iki", "üç dört", "beş"]);
    }
}
