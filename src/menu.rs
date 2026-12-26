//! QR menü (Renstek Menu): misafirin telefonuna giden, yalnızca okunan menü.
//! POS belgesinden sadece aşağıda adı geçen alanlar alınır; adisyonlar, garsonlar, PIN'ler ve raporlar bu yanıta girmez.
use crate::util::*;
use serde_json::{json, Value};

/// POS verisinden (renstek-pos-v1) herkese açık menü
pub fn public(pos: &Value, setup: &Value) -> Value {
    let name = Some(s(setup, "name")).filter(|n| !n.is_empty()).unwrap_or_else(|| s(pos, "bizName"));
    let prods: Vec<Value> = arr(pos, "prods").iter().filter(|p| !s(p, "n").is_empty()).map(|p| json!({
        "id": s(p, "id"), "cat": s(p, "cat"), "n": s(p, "n"), "price": f(p, "price"), "on": t(p, "on"),
        "vars": texts(p, "vars"), "ing": texts(p, "ing"), "por": t(p, "por"),
    })).collect();
    // ürünü olmayan kategori menüde görünmez
    let cats: Vec<Value> = arr(pos, "cats").iter().filter(|c| prods.iter().any(|p| p["cat"] == s(c, "id").as_str()))
        .map(|c| json!({ "id": s(c, "id"), "n": s(c, "n"), "c": s(c, "c") })).collect();
    let outlets: Vec<Value> = arr(pos, "outlets").iter().map(|o| json!({ "id": s(o, "id"), "n": s(o, "n") })).collect();
    // geçici ek masalar hesap kapanınca silinir, QR'ı olmaz
    let tables: Vec<Value> = arr(pos, "tables").iter().filter(|x| !t(x, "temp"))
        .map(|x| json!({ "id": s(x, "id"), "n": s(x, "n"), "area": s(x, "area"), "outlet": s(x, "outlet") })).collect();
    json!({ "name": name, "cats": cats, "prods": prods, "outlets": outlets, "tables": tables })
}
fn texts(v: &Value, k: &str) -> Vec<String> { arr(v, k).iter().map(|x| js_str(Some(x))).filter(|x| !x.is_empty()).collect() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_public_fields() {
        let pos = json!({
            "bizName": "Eski ad", "staff": "Ayşe", "waiters": [{ "n": "Ayşe", "pin": "9876" }],
            "open": { "rest-S1": { "id": "A1001", "lines": [{ "n": "Kola" }] } }, "checks": [{ "id": "A1000" }],
            "cats": [{ "id": "ice", "n": "İçecek", "c": "#123456", "vat": 10 }, { "id": "bos", "n": "Boş" }],
            "prods": [{ "id": "p1", "cat": "ice", "n": "Kola", "price": 80, "on": true, "vars": ["Normal", "Zero"], "cost": 12 }, { "id": "p2", "cat": "ice", "n": "Ayran", "price": 60, "on": false }],
            "outlets": [{ "id": "rest", "n": "Restoran", "areas": [] }],
            "tables": [{ "id": "rest-S1", "n": "S1", "area": "Salon", "outlet": "rest" }, { "id": "x", "n": "E1", "outlet": "rest", "temp": true }]
        });
        let m = public(&pos, &json!({ "name": "Deniz Otel", "staff": [{ "n": "Ali", "pin": "5432" }] }));
        assert_eq!(m["name"], "Deniz Otel");
        assert_eq!(m["cats"].as_array().unwrap().len(), 1);
        assert_eq!(m["tables"].as_array().unwrap().len(), 1);
        assert_eq!(m["prods"][0]["price"], 80.0);
        assert_eq!(m["prods"][1]["on"], false);
        let txt = m.to_string();
        for gizli in ["9876", "5432", "Ayşe", "Ali", "A1001", "A1000", "cost", "vat"] { assert!(!txt.contains(gizli), "{gizli} sızdı"); }
    }
    #[test]
    fn empty_is_fine() {
        let m = public(&Value::Null, &Value::Null);
        assert_eq!(m["name"], "");
        assert!(m["prods"].as_array().unwrap().is_empty());
    }
}
