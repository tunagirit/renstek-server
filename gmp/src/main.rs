#![cfg_attr(not(windows), allow(dead_code, unused_imports))]
//! Renstek GMP köprüsü
//!
//! Renstek Server ile Ingenico yazarkasa POS cihazları (ör. Move/5000F, iWE280, IDE280) arasında
//! köprü. Cihazla Worldline/Ingenico'nun GMPSmartDLL.dll dosyası üzerinden (GMP3) konuşur.
//! DLL lisanslıdır ve bu programla dağıtılmaz: işletme kendi DLL'ini sunucuya yükler.
//!
//! DLL 32 ya da 64 bit olabilir; sunucu, DLL'in bit sayısına uyan köprüyü (x86 / x64) çalıştırır.
//! Çalışma klasöründe GMPSmartDLL.dll ve GMP.XML (bağlantı ayarları; sunucu üretir) bulunur.
//!
//! Protokol: standart girişten satır satır JSON istek, standart çıkışa satır satır JSON yanıt.
//!   {"op":"echo"} · {"op":"paired"} · {"op":"pair", ...} · {"op":"depts"} · {"op":"sale", ...}
//! Her yanıtta "rc" (GMP dönüş kodu) ve "ok" bulunur.
//!
//! Güvenlik kuralları (para hareketi):
//!  - Ödeme çağrısı (FP3_Payment) hiçbir koşulda kendiliğinden TEKRARLANMAZ.
//!  - Ödeme cevapsız kalırsa (zaman aşımı) fiş cihazdan okunur; okunamazsa sonuç "unknown" döner
//!    ve fişe dokunulmaz. Kasiyer cihazdan bakar.
//!  - Cihazda önceki bir satıştan kalan açık fiş: ödemesi yoksa iptal edilir; tam ödenmişse
//!    basılıp kapatılır ve bu satış BAŞLATILMAZ; yarım ödenmişse dokunulmaz.
use serde_json::{json, Value};
use std::io::{BufRead, Write};

/* ---------- GMP dönüş kodları ---------- */
pub const OK: u32 = 0;
pub const TIMEOUT: u32 = 0xF003;
pub const TIMEOUT2: u32 = 0xF007;
pub const RECV_BUSY: u32 = 0xF01C;
pub const ALREADY_DONE: u32 = 2080;   // cihazda açık fiş var
pub const PAYMENT_FAILED: u32 = 2085;
pub const PAYMENT_FAILED_BANK: u32 = 2086;
pub const NO_INTERFACE: u32 = 0xF000;

const T_DEFAULT: i32 = 10_000;
const T_CARD: i32 = 90_000;
const T_PRINT: i32 = 100_000;
const TL: u32 = 949;
const PAY_CASH: u32 = 1;
const PAY_CARD: u32 = 4;
const FLAGS_RELOAD: u64 = 1 | 2 | 4;   // yazıcı + ödeme + kalem ayrıntısı

/// Ödeme cevapsız kaldı mı (para hareket etmiş OLABİLİR)?
pub fn uncertain(rc: u32) -> bool { matches!(rc, TIMEOUT | TIMEOUT2 | RECV_BUSY) }

/// Dönüş kodunun Türkçe açıklaması (kasiyere gösterilir)
pub fn msg(rc: u32) -> &'static str {
    match rc {
        0 => "Tamam",
        0x0020 => "Yazarkasada kâğıt bitti",
        2009 => "Cihaz girilen bilgiyi kabul etmedi",
        2021 => "Ödeme tamamlanmadan fiş kapatılamaz",
        2053 => "Yazarkasada kasiyer girişi yapılmamış",
        2064 => "Bu işleme cihazda izin verilmiyor (TSM)",
        2067 => "Fiş tutar sınırı aşıldı",
        2069 => "Fişte kart ödemesi var, iptal edilemez",
        2080 => "Cihazda açık fiş var",
        2085 => "Ödeme alınamadı",
        2086 => "Banka ödemeyi onaylamadı",
        2097 => "Cihazda tamamlanmamış işlem var",
        2310 => "Cihazın tarihi/saati uyumsuz",
        2317 | 2341 => "Cihazda açık işlem bulunamadı",
        2334 => "Bağlanılan cihaz eşleştirilen cihaz değil",
        2357 => "Fiş mali hafızaya yazıldı, iptal edilemez",
        2417 => "Yazarkasada Z raporu alınması gerekiyor",
        0xF000 => "Cihaza bağlanılamadı (IP / port ayarını kontrol edin)",
        0xF003 | 0xF007 => "Cihaz zamanında cevap vermedi",
        0xF01B => "Cihaz cevap vermiyor (bağlantı ya da GMP3 ayarı)",
        0xF01C => "Cihaz meşgul",
        0xF020 => "Cihazla eşleştirme yapılmamış",
        _ => "Cihaz hata kodu",
    }
}

/* ---------- Türkçe karakterler: DLL tek baytlık Türkçe kod sayfası (1254) bekler ---------- */
pub fn enc(s: &str) -> Vec<u8> {
    let mut o = Vec::with_capacity(s.len() + 1);
    for c in s.chars() {
        o.push(match c {
            'Ğ' => 0xD0, 'Ü' => 0xDC, 'Ş' => 0xDE, 'İ' => 0xDD, 'Ö' => 0xD6, 'Ç' => 0xC7,
            'ğ' => 0xF0, 'ü' => 0xFC, 'ş' => 0xFE, 'ö' => 0xF6, 'ç' => 0xE7, 'ı' => 0xFD, '€' => 0x80,
            c if (c as u32) < 0x100 => c as u8,
            _ => b'?',
        });
    }
    o.push(0);
    o
}
pub fn dec(b: &[u8]) -> String {
    b.iter().take_while(|x| **x != 0).map(|x| match x {
        0xD0 => 'Ğ', 0xDC => 'Ü', 0xDE => 'Ş', 0xDD => 'İ', 0xD6 => 'Ö', 0xC7 => 'Ç',
        0xF0 => 'ğ', 0xFC => 'ü', 0xFE => 'ş', 0xF6 => 'ö', 0xE7 => 'ç', 0xFD => 'ı', 0x80 => '€',
        x => *x as char,
    }).collect()
}
fn parse(b: &[u8]) -> Value { serde_json::from_str(&dec(b)).unwrap_or(Value::Null) }
/// Sıfırlarla dolu bayt dizisinin base64 hâli (DLL'in örnek kodu bayt dizilerini böyle gönderir)
pub fn zeros_b64(n: usize) -> String {
    let full = n / 3; let rest = n % 3;
    let mut s = "AAAA".repeat(full);
    if rest == 1 { s.push_str("AA=="); } else if rest == 2 { s.push_str("AAA="); }
    s
}
fn num(v: &Value, k: &str) -> i64 { v.get(k).and_then(|x| x.as_i64()).unwrap_or(0) }
fn st(v: &Value, k: &str) -> String { v.get(k).and_then(|x| x.as_str()).unwrap_or("").trim().to_string() }

/* ---------- istek gövdeleri (GMPSmartDLL JSON biçimi) ---------- */
pub fn item_json(name: &str, unit: u32, qty: u32, dept: u8, discount: u32) -> String {
    let promo = if discount > 0 { json!({ "type": 1, "amount": discount, "ticketMsg": "" }) } else { Value::Null };
    json!({
        "type": 1, "subType": 0, "deptIndex": dept, "taxRate": 0, "unitType": 0, "amount": unit, "currency": TL,
        "count": qty, "flag": 0, "countPrecition": 0, "pluPriceIndex": 0, "name": name, "barcode": "",
        "firm": null, "invoiceNo": null, "subscriberId": null, "tckno": null, "Reserved": 0, "Date": null,
        "promotion": promo, "OnlineInvoiceItemExceptionCode": 0
    }).to_string()
}
pub fn payment_json(kind: u32, amount: u32) -> String {
    json!({
        "typeOfPayment": kind, "subtypeOfPayment": 0, "payAmount": amount, "payAmountBonus": 0, "payAmountCurrencyCode": TL,
        "bankBkmId": 0, "numberOfinstallments": 0, "terminalId": zeros_b64(8), "BankPaymentUniqueId": "",
        "OrgTransData": { "TransactionAmount": 0, "LoyaltyAmount": 0, "NumberOfinstallments": 0, "AuthorizationCode": null, "rrn": null,
            "TransactionDate": null, "MerchantId": null, "TransactionType": 0, "referenceCodeOfTransaction": null },
        "batchNo": 0, "stanNo": 0, "rawDataLen": 0, "rawData": zeros_b64(512), "paymentName": "", "paymentInfo": null,
        "transactionFlag": 0, "flags": 0, "LoyaltyCustomerId": null, "PaymentProvisionId": null, "LoyaltyServiceId": 0
    }).to_string()
}

/// Fişin özet bilgisi
pub fn ticket_info(t: &Value) -> Value {
    let pays: Vec<&Value> = t.get("stPayment").and_then(|p| p.as_array()).map(|a| a.iter().filter(|p| p.is_object() && num(p, "payAmount") > 0).collect()).unwrap_or_default();
    let last = pays.last().and_then(|p| p.get("stBankPayment")).cloned().unwrap_or(Value::Null);
    let pan = last.get("stCard").map(|c| st(c, "pan")).unwrap_or_default();
    json!({
        "total": num(t, "TotalReceiptAmount"), "paid": num(t, "TotalReceiptPayment"),
        "fno": num(t, "FNo"), "zno": num(t, "ZNo"),
        "bank": st(&last, "bankName"), "auth": st(&last, "authorizeCode"), "rrn": st(&last, "rrn"),
        "last4": pan.chars().filter(|c| c.is_ascii_digit()).collect::<String>().chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect::<String>(),
        "bankErr": st(t, "LastPaymentErrorMsg"), "bankErrCode": st(t, "LastPaymentErrorCode"),
    })
}

/* ---------- DLL çağrıları ---------- */
pub trait Gmp {
    fn iface(&mut self) -> u32;
    fn echo(&mut self, h: u32) -> (u32, Value);
    fn paired(&mut self, h: u32) -> bool;
    fn pair(&mut self, h: u32, req: &str) -> (u32, Value);
    fn depts(&mut self, h: u32) -> (u32, Value, Value);
    fn start(&mut self, h: u32) -> (u32, u64);
    fn header(&mut self, h: u32, t: u64) -> u32;
    fn flags(&mut self, h: u32, t: u64, set: u64) -> u32;
    fn item(&mut self, h: u32, t: u64, item: &str) -> (u32, Value);
    fn payment(&mut self, h: u32, t: u64, req: &str) -> (u32, Value);
    fn ticket(&mut self, h: u32, t: u64) -> (u32, Value);
    fn void_all(&mut self, h: u32, t: u64) -> u32;
    fn print_totals(&mut self, h: u32, t: u64) -> u32;
    fn print_before_mf(&mut self, h: u32, t: u64) -> u32;
    fn print_mf(&mut self, h: u32, t: u64) -> u32;
    fn close(&mut self, h: u32, t: u64) -> u32;
}

fn err(rc: u32, step: &str) -> Value { json!({ "ok": false, "rc": rc, "step": step, "error": msg(rc) }) }

/// Fişi bas ve kapat. Ödeme ALINMIŞTIR; buradaki hata yalnız uyarıdır.
fn finish(g: &mut dyn Gmp, h: u32, t: u64) -> Option<String> {
    type Step = fn(&mut dyn Gmp, u32, u64) -> u32;
    let steps: [(&str, Step); 4] = [
        ("PrintTotalsAndPayments", |g, h, t| g.print_totals(h, t)),
        ("PrintBeforeMF", |g, h, t| g.print_before_mf(h, t)),
        ("PrintMF", |g, h, t| g.print_mf(h, t)),
        ("Close", |g, h, t| g.close(h, t)),
    ];
    for (step, f) in steps {
        let rc = f(g, h, t);
        if rc != OK { return Some(format!("Ödeme alındı ama fiş tamamlanamadı ({step}: {}). Yazarkasadan kontrol edin.", msg(rc))); }
    }
    None
}

/// Satış: fiş aç → kalemler → (önceki nakit) → kart → bas ve kapat
pub fn sale(g: &mut dyn Gmp, req: &Value) -> Value {
    let h = g.iface(); if h == 0 { return err(NO_INTERFACE, "Interface"); }
    let lines = req.get("lines").and_then(|l| l.as_array()).cloned().unwrap_or_default();
    let expect = num(req, "total");
    let card = num(req, "card");
    let cash = num(req, "cash");
    let kind = if req.get("method").and_then(|m| m.as_str()) == Some("cash") { PAY_CASH } else { PAY_CARD };
    if lines.is_empty() || expect <= 0 || card < 0 || cash < 0 || card + cash != expect { return json!({ "ok": false, "rc": 0, "step": "Check", "error": "Satış bilgisi eksik ya da tutarlar uyuşmuyor" }); }

    let (mut rc, mut t) = g.start(h);
    if rc == ALREADY_DONE {
        // önceki satıştan kalan açık fiş
        let (trc, tk) = g.ticket(h, t);
        if trc != OK { return err(trc, "OpenTicket"); }
        let i = ticket_info(&tk);
        let (total, paid) = (i["total"].as_i64().unwrap_or(0), i["paid"].as_i64().unwrap_or(0));
        if paid > 0 && paid >= total {
            let warn = finish(g, h, t);
            return json!({ "ok": false, "rc": ALREADY_DONE, "step": "OpenTicket", "prev": i, "warn": warn,
                "error": format!("Yazarkasada önceki bir satışın ödemesi alınmış açık fişi vardı ({},{:02} TL); fiş tamamlandı. Bu ödemeyi yeniden başlatın.", paid / 100, paid % 100) });
        }
        if paid > 0 { return json!({ "ok": false, "rc": ALREADY_DONE, "step": "OpenTicket", "prev": i, "error": "Yazarkasada yarım ödenmiş açık fiş var. Cihazdan tamamlayın ya da iptal edin." }); }
        let vrc = g.void_all(h, t);
        if vrc != OK { return err(vrc, "VoidStale"); }
        let s = g.start(h); rc = s.0; t = s.1;
    }
    if rc != OK { return err(rc, "Start"); }
    let abort = |g: &mut dyn Gmp, rc: u32, step: &str| { g.void_all(h, t); err(rc, step) };

    let rc = g.header(h, t); if rc != OK { return abort(g, rc, "TicketHeader"); }
    let rc = g.flags(h, t, FLAGS_RELOAD); if rc != OK { return abort(g, rc, "OptionFlags"); }
    for l in &lines {
        let name: String = st(l, "name").chars().take(32).collect();
        let (unit, qty, dept, disc) = (num(l, "unit"), num(l, "qty"), num(l, "dept"), num(l, "disc"));
        if unit <= 0 || qty <= 0 || !(0..=255).contains(&dept) || disc < 0 { return abort(g, 0, "Line"); }
        let (rc, _) = g.item(h, t, &item_json(if name.is_empty() { "Ürün" } else { &name }, unit as u32, qty as u32, dept as u8, disc as u32));
        if rc != OK { return abort(g, rc, "ItemSale"); }
    }
    // cihazın hesapladığı toplam bizimkiyle aynı olmalı; değilse hiçbir ödeme alınmaz
    let (trc, tk) = g.ticket(h, t);
    if trc != OK { return abort(g, trc, "GetTicket"); }
    let total = num(&tk, "TotalReceiptAmount");
    if total != expect {
        g.void_all(h, t);
        return json!({ "ok": false, "rc": 0, "step": "Total", "error": format!("Yazarkasanın hesapladığı toplam ({},{:02} TL) adisyonla ({},{:02} TL) uyuşmuyor; fiş iptal edildi.", total / 100, total % 100, expect / 100, expect % 100) });
    }
    if cash > 0 {
        let (rc, _) = g.payment(h, t, &payment_json(PAY_CASH, cash as u32));
        if rc != OK { return abort(g, rc, "CashPayment"); }
    }
    if card > 0 {
        let (prc, ptk) = g.payment(h, t, &payment_json(kind, card as u32));
        if prc != OK {
            // ödeme TEKRARLANMAZ; cihaza sorulur
            let (trc, tk) = g.ticket(h, t);
            let i = if trc == OK { ticket_info(&tk) } else { ticket_info(&ptk) };
            let (tot, paid) = (i["total"].as_i64().unwrap_or(0), i["paid"].as_i64().unwrap_or(0));
            if trc == OK && paid >= tot && tot > 0 {
                let warn = finish(g, h, t);
                return json!({ "ok": true, "rc": prc, "info": i, "warn": warn });
            }
            if trc != OK && uncertain(prc) {
                return json!({ "ok": false, "rc": prc, "step": "Payment", "unknown": true,
                    "error": "Yazarkasa ödeme sonucunu bildirmedi. Cihaz ekranına bakın: ödeme onaylandıysa kasada elle Onaylandı deyin, onaylanmadıysa cihazdan fişi iptal edin." });
            }
            // ödeme alınmadı: fiş iptal edilir (önceki nakit kaydı da)
            let vrc = g.void_all(h, t);
            let bank = i["bankErr"].as_str().unwrap_or("").to_string();
            return json!({ "ok": false, "rc": prc, "step": "Payment", "declined": true, "voided": vrc == OK,
                "error": if bank.is_empty() { msg(prc).to_string() } else { format!("{}: {bank}", msg(prc)) } });
        }
    }
    // ödeme alındı
    let (trc, tk) = g.ticket(h, t);
    let info = if trc == OK { ticket_info(&tk) } else { json!({}) };
    let warn = finish(g, h, t);
    json!({ "ok": true, "rc": OK, "info": info, "warn": warn })
}

pub fn handle(g: &mut dyn Gmp, req: &Value) -> Value {
    let op = req.get("op").and_then(|o| o.as_str()).unwrap_or("");
    match op {
        "echo" => {
            let h = g.iface(); if h == 0 { return err(NO_INTERFACE, "Interface"); }
            let (rc, e) = g.echo(h);
            if rc != OK { return err(rc, "Echo"); }
            json!({ "ok": true, "rc": OK, "paired": g.paired(h), "echo": e })
        }
        "pair" => {
            let h = g.iface(); if h == 0 { return err(NO_INTERFACE, "Interface"); }
            let (rc, _) = g.echo(h); if rc != OK { return err(rc, "Echo"); }
            let body = json!({
                "szProcOrderNumber": "000001", "szProcDate": st(req, "date"), "szProcTime": st(req, "time"),
                "szExternalDeviceBrand": req.get("brand").and_then(|b| b.as_str()).unwrap_or("INGENICO"),
                "szExternalDeviceModel": req.get("model").and_then(|b| b.as_str()).unwrap_or("RENSTEK"),
                "szExternalDeviceSerialNumber": st(req, "serial"), "szEcrSerialNumber": st(req, "ecrSerial"),
            }).to_string();
            let (rc, resp) = g.pair(h, &body);
            if rc != OK { return err(rc, "Pairing"); }
            json!({ "ok": true, "rc": OK, "device": { "brand": st(&resp, "szEcrBrand"), "model": st(&resp, "szEcrModel"), "serial": st(&resp, "szEcrSerialNumber"), "version": st(&resp, "szVersionNumber") } })
        }
        "depts" => {
            let h = g.iface(); if h == 0 { return err(NO_INTERFACE, "Interface"); }
            let (rc, d, r) = g.depts(h);
            if rc != OK { return err(rc, "Departments"); }
            let rates: Vec<i64> = r.as_array().map(|a| a.iter().map(|x| num(x, "taxRate")).collect()).unwrap_or_default();
            let list: Vec<Value> = d.as_array().map(|a| a.iter().enumerate().filter(|(_, x)| x.is_object()).map(|(i, x)| {
                let ti = num(x, "u8TaxIndex") as usize;
                json!({ "i": i, "name": st(x, "szDeptName"), "rate": rates.get(ti).copied() })
            }).collect()).unwrap_or_default();
            json!({ "ok": true, "rc": OK, "depts": list })
        }
        "sale" => sale(g, req),
        "ping" => json!({ "ok": true, "rc": OK }),
        _ => json!({ "ok": false, "rc": 0, "error": "Bilinmeyen işlem" }),
    }
}

#[cfg(windows)]
mod dll;

fn main() {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    #[cfg(windows)]
    let mut g: Box<dyn Gmp> = match dll::Dll::load() {
        Ok(d) => Box::new(d),
        Err(e) => { let _ = writeln!(out, "{}", json!({ "ok": false, "rc": 0, "fatal": true, "error": e })); return; }
    };
    #[cfg(not(windows))]
    { let _ = writeln!(out, "{}", json!({ "ok": false, "rc": 0, "fatal": true, "error": "Ingenico bağlantısı yalnızca Windows'ta çalışır" })); return; }
    #[cfg(windows)]
    {
        let _ = writeln!(out, "{}", json!({ "ok": true, "rc": 0, "ready": true, "bits": usize::BITS }));
        let _ = out.flush();
        for line in stdin.lock().lines() {
            let Ok(line) = line else { break };
            if line.trim().is_empty() { continue; }
            let req: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
            let mut res = handle(g.as_mut(), &req);
            if let Some(id) = req.get("id") { res["id"] = id.clone(); }
            let _ = writeln!(out, "{res}");
            let _ = out.flush();
        }
    }
    #[cfg(not(windows))]
    drop(stdin);
}

#[cfg(test)]
mod tests;
