use super::*;

/// Sahte yazarkasa: çağrıları kaydeder, ödeme sonucunu ayarlanabilir kılar
#[derive(Default)]
struct Mock {
    calls: Vec<String>,
    total: i64,
    paid: i64,
    start_rc: Vec<u32>,       // sırayla dönecek Start kodları
    pay_rc: u32,              // kart ödemesinin kodu
    pay_takes: bool,          // ödeme kodu hatalı olsa da para çekildi mi
    ticket_fail_after_pay: bool,
    stale: Option<(i64, i64)>,
}
impl Mock {
    fn tk(&self) -> Value { json!({ "TotalReceiptAmount": self.total, "TotalReceiptPayment": self.paid, "FNo": 12, "ZNo": 3,
        "stPayment": [{ "payAmount": self.paid, "stBankPayment": { "bankName": "TEST BANK", "authorizeCode": "A1", "rrn": "R1", "stCard": { "pan": "4111********1234" } } }] }) }
    fn n(&self, s: &str) -> usize { self.calls.iter().filter(|c| c.starts_with(s)).count() }
}
impl Gmp for Mock {
    fn iface(&mut self) -> u32 { 7 }
    fn echo(&mut self, _: u32) -> (u32, Value) { (OK, json!({})) }
    fn paired(&mut self, _: u32) -> bool { true }
    fn pair(&mut self, _: u32, _: &str) -> (u32, Value) { (OK, json!({})) }
    fn depts(&mut self, _: u32) -> (u32, Value, Value) {
        (OK, json!([{ "szDeptName": "YEMEK", "u8TaxIndex": 1 }, null]), json!([{ "taxRate": 2000 }, { "taxRate": 1000 }]))
    }
    fn start(&mut self, _: u32) -> (u32, u64) {
        self.calls.push("start".into());
        let rc = if self.start_rc.is_empty() { OK } else { self.start_rc.remove(0) };
        if rc == ALREADY_DONE { if let Some((t, p)) = self.stale { self.total = t; self.paid = p; } }
        (rc, 99)
    }
    fn header(&mut self, _: u32, _: u64) -> u32 { self.calls.push("header".into()); OK }
    fn flags(&mut self, _: u32, _: u64, _: u64) -> u32 { OK }
    fn item(&mut self, _: u32, _: u64, item: &str) -> (u32, Value) {
        let v: Value = serde_json::from_str(item).unwrap();
        self.total += num(&v, "amount") * num(&v, "count") - v["promotion"].get("amount").and_then(|a| a.as_i64()).unwrap_or(0);
        self.calls.push(format!("item {}", v["name"].as_str().unwrap()));
        (OK, self.tk())
    }
    fn payment(&mut self, _: u32, _: u64, req: &str) -> (u32, Value) {
        let v: Value = serde_json::from_str(req).unwrap();
        let (kind, amt) = (num(&v, "typeOfPayment"), num(&v, "payAmount"));
        self.calls.push(format!("pay {kind} {amt}"));
        if kind == PAY_CASH as i64 { self.paid += amt; return (OK, self.tk()); }
        if self.pay_rc == OK || self.pay_takes { self.paid += amt; }
        (self.pay_rc, self.tk())
    }
    fn ticket(&mut self, _: u32, _: u64) -> (u32, Value) {
        self.calls.push("ticket".into());
        if self.ticket_fail_after_pay && self.n("pay 4") > 0 { return (TIMEOUT, Value::Null); }
        (OK, self.tk())
    }
    fn void_all(&mut self, _: u32, _: u64) -> u32 { self.calls.push("void".into()); self.total = 0; self.paid = 0; OK }
    fn print_totals(&mut self, _: u32, _: u64) -> u32 { OK }
    fn print_before_mf(&mut self, _: u32, _: u64) -> u32 { OK }
    fn print_mf(&mut self, _: u32, _: u64) -> u32 { self.calls.push("mf".into()); OK }
    fn close(&mut self, _: u32, _: u64) -> u32 { self.calls.push("close".into()); OK }
}

fn req() -> Value {
    json!({ "lines": [ { "name": "Köfte", "unit": 25000, "qty": 2, "dept": 0, "disc": 0 }, { "name": "Ayran", "unit": 4000, "qty": 1, "dept": 1, "disc": 1000 } ],
        "total": 53000, "card": 53000, "cash": 0 })
}

#[test]
fn success() {
    let mut m = Mock::default();
    let r = sale(&mut m, &req());
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["info"]["fno"], 12);
    assert_eq!(r["info"]["last4"], "1234");
    assert_eq!(m.n("pay 4 53000"), 1);
    assert_eq!(m.n("close"), 1);
    assert_eq!(m.n("void"), 0);
}

#[test]
fn declined_voids_and_never_retries() {
    let mut m = Mock { pay_rc: PAYMENT_FAILED_BANK, ..Default::default() };
    let r = sale(&mut m, &req());
    assert_eq!(r["ok"], false);
    assert_eq!(r["declined"], true);
    assert_eq!(m.n("pay"), 1);
    assert_eq!(m.n("void"), 1);
    assert_eq!(m.n("close"), 0);
}

#[test]
fn timeout_but_paid_finishes() {
    let mut m = Mock { pay_rc: TIMEOUT, pay_takes: true, ..Default::default() };
    let r = sale(&mut m, &req());
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(m.n("pay"), 1);
    assert_eq!(m.n("close"), 1);
    assert_eq!(m.n("void"), 0);
}

#[test]
fn timeout_unknown_leaves_ticket() {
    let mut m = Mock { pay_rc: TIMEOUT, ticket_fail_after_pay: true, ..Default::default() };
    let r = sale(&mut m, &req());
    assert_eq!(r["ok"], false);
    assert_eq!(r["unknown"], true);
    assert_eq!(m.n("pay"), 1);
    assert_eq!(m.n("void"), 0);
    assert_eq!(m.n("close"), 0);
}

#[test]
fn stale_unpaid_ticket_is_voided() {
    let mut m = Mock { start_rc: vec![ALREADY_DONE], stale: Some((1000, 0)), ..Default::default() };
    let r = sale(&mut m, &req());
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(m.n("start"), 2);
    assert_eq!(m.n("void"), 1);
}

#[test]
fn stale_paid_ticket_is_finished_not_sold() {
    let mut m = Mock { start_rc: vec![ALREADY_DONE], stale: Some((1000, 1000)), ..Default::default() };
    let r = sale(&mut m, &req());
    assert_eq!(r["ok"], false);
    assert!(r["prev"].is_object());
    assert_eq!(m.n("close"), 1);
    assert_eq!(m.n("pay"), 0);
    assert_eq!(m.n("header"), 0);
}

#[test]
fn stale_half_paid_untouched() {
    let mut m = Mock { start_rc: vec![ALREADY_DONE], stale: Some((1000, 400)), ..Default::default() };
    let r = sale(&mut m, &req());
    assert_eq!(r["ok"], false);
    assert_eq!(m.n("void"), 0);
    assert_eq!(m.n("close"), 0);
}

#[test]
fn total_mismatch_voids_before_payment() {
    let mut q = req(); q["total"] = json!(54000); q["card"] = json!(54000);
    let mut m = Mock::default();
    let r = sale(&mut m, &q);
    assert_eq!(r["step"], "Total");
    assert_eq!(m.n("pay"), 0);
    assert_eq!(m.n("void"), 1);
}

#[test]
fn split_cash_then_card() {
    let mut q = req(); q["cash"] = json!(3000); q["card"] = json!(50000);
    let mut m = Mock::default();
    let r = sale(&mut m, &q);
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(m.n("pay 1 3000"), 1);
    assert_eq!(m.n("pay 4 50000"), 1);
}

#[test]
fn bad_amounts_rejected() {
    let mut q = req(); q["card"] = json!(1);
    let mut m = Mock::default();
    assert_eq!(sale(&mut m, &q)["ok"], false);
    assert_eq!(m.n("start"), 0);
}

#[test]
fn depts_maps_rates() {
    let mut m = Mock::default();
    let r = handle(&mut m, &json!({ "op": "depts" }));
    assert_eq!(r["depts"][0]["rate"], 1000);
    assert_eq!(r["depts"].as_array().unwrap().len(), 1);
}

#[test]
fn turkish_roundtrip() {
    let s = "ĞÜŞİÖÇ ğüşıöç";
    assert_eq!(dec(&enc(s)), s);
    assert_eq!(zeros_b64(8), "AAAAAAAAAAA=");
    assert_eq!(zeros_b64(512).len(), 684);
}
