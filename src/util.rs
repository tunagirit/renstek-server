//! Yardımcılar: Türkçe büyük/küçük harf, para ve sayı biçimi, JSON değerlerine JavaScript gibi erişim.
use serde_json::Value;

/// Şu anki zaman (ms, Unix).
pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// `toLocaleLowerCase('tr')`: I → ı, İ → i.
pub fn tr_lower(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            'I' => o.push('ı'),
            'İ' => o.push('i'),
            _ => o.extend(c.to_lowercase()),
        }
    }
    o
}

/// `toLocaleUpperCase('tr')`: i → İ, ı → I.
pub fn tr_upper(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            'i' => o.push('İ'),
            'ı' => o.push('I'),
            _ => o.extend(c.to_uppercase()),
        }
    }
    o
}

/// İlk harfi büyüt (Türkçe).
pub fn cap_tr(s: &str) -> String {
    let mut it = s.chars();
    match it.next() {
        Some(f) => tr_upper(&f.to_string()) + it.as_str(),
        None => String::new(),
    }
}

/// JavaScript'in sayıyı metne çevirmesi gibi: 3 → "3", 1.5 → "1.5".
pub fn js_num(f: f64) -> String {
    if f.is_finite() && f.fract() == 0.0 && f.abs() < 1e21 { format!("{}", f as i64) } else if f.is_nan() { "NaN".into() } else { format!("{}", f) }
}

/// Binlik ayırıcıyla tam sayı: 12345 → "12.345".
pub fn group(n: u64) -> String {
    let s = n.to_string();
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 { o.push('.'); }
        o.push(c);
    }
    o
}

/// `'₺' + n.toLocaleString('tr-TR', { maximumFractionDigits: 2 })`
pub fn fmt_money(n: f64) -> String {
    let n = if n.is_finite() { n } else { 0.0 };
    let cents = (n.abs() * 100.0).round() as u64;
    let (int, frac) = (cents / 100, cents % 100);
    let mut s = String::from("₺");
    if n < 0.0 && cents > 0 { s.push('-'); }
    s.push_str(&group(int));
    if frac > 0 {
        let f = format!("{:02}", frac);
        s.push(',');
        s.push_str(f.trim_end_matches('0'));
    }
    s
}

/* ---------- JSON değerine JavaScript gibi erişim ---------- */

/// JavaScript doğruluğu (truthy).
pub fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().map(|f| f != 0.0 && !f.is_nan()).unwrap_or(false),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

/// `String(x)`; yoksa boş metin.
pub fn js_str(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => js_num(n.as_f64().unwrap_or(0.0)),
        Some(Value::Bool(b)) => b.to_string(),
        Some(o) => o.to_string(),
    }
}

/// `+x || 0`
pub fn js_f(v: Option<&Value>) -> f64 {
    let f = match v {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(s)) => { let t = s.trim(); if t.is_empty() { 0.0 } else { t.parse().unwrap_or(0.0) } }
        Some(Value::Bool(b)) => if *b { 1.0 } else { 0.0 },
        _ => 0.0,
    };
    if f.is_nan() { 0.0 } else { f }
}

pub fn s(v: &Value, k: &str) -> String { js_str(v.get(k)) }
pub fn f(v: &Value, k: &str) -> f64 { js_f(v.get(k)) }
pub fn t(v: &Value, k: &str) -> bool { truthy(v.get(k)) }
/// Dizi alanı (yoksa boş).
pub fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    match v.get(k) { Some(Value::Array(a)) => a, _ => &[] }
}
/// Metin dizisini birleştir: `(x || []).join(sep)`
pub fn join(v: &Value, k: &str, sep: &str) -> String {
    arr(v, k).iter().map(|x| js_str(Some(x))).collect::<Vec<_>>().join(sep)
}

/// HTML kaçışı.
pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            _ => o.push(c),
        }
    }
    o
}

/// JSON metin değeri olarak (tırnaklı).
pub fn jstr(s: &str) -> String { Value::String(s.to_string()).to_string() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn money() {
        assert_eq!(fmt_money(1360.0), "₺1.360");
        assert_eq!(fmt_money(1020.5), "₺1.020,5");
        assert_eq!(fmt_money(12.25), "₺12,25");
        assert_eq!(fmt_money(0.0), "₺0");
        assert_eq!(fmt_money(1234567.0), "₺1.234.567");
    }
    #[test]
    fn lower() {
        assert_eq!(tr_lower("IŞIK İzmir"), "ışık izmir");
        assert_eq!(cap_tr("ilk"), "İlk");
        assert_eq!(js_num(1.5), "1.5");
        assert_eq!(js_num(3.0), "3");
    }
}
