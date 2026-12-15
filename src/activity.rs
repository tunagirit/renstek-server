//! İşlem kayıtları (activity log): bir kayıt (doc) her kaydedildiğinde önceki hâliyle
//! karşılaştırılır ve anlamlı olaylar çıkarılır: kim, nerede, ne yaptı.
use crate::util::*;
use indexmap::IndexMap;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Default)]
pub struct Ev {
    pub app: String,
    pub kind: String,
    pub who: String,
    pub place: String,
    pub text: String,
    pub detail: String,
    pub r#ref: String,
    pub t: Option<i64>,
}

const OUTLETS: [(&str, &str); 4] = [("rest", "Restoran"), ("lobby", "Lobi Bar"), ("pool", "Havuz Bar"), ("rs", "Oda servisi")];

fn pay_name(m: &str) -> Option<&'static str> {
    match m { "cash" => Some("Nakit"), "card" => Some("Kredi kartı"), "room" => Some("Odaya yaz"), _ => None }
}

/// Son ünlüye göre "-sız/-siz/-suz/-süz": soğan → soğansız
fn siz(w: &str) -> String {
    let s = tr_lower(w.trim());
    let v = s.chars().rev().find(|c| "aıoueiöü".contains(*c)).unwrap_or('e');
    let suf = match v { 'a' | 'ı' => "sız", 'e' | 'i' => "siz", 'o' | 'u' => "suz", _ => "süz" };
    s + suf
}
fn rm_text(l: &Value) -> String {
    let rm = arr(l, "rm");
    if rm.is_empty() { return String::new(); }
    cap_tr(&rm.iter().map(|x| siz(&js_str(Some(x)))).collect::<Vec<_>>().join(", "))
}
pub fn por_txt(v: f64) -> String {
    (if v == 0.5 { "Yarım".to_string() } else { js_num(v).replace('.', ",") }) + " porsiyon"
}
/// Porsiyon, çeşit, çıkarılan malzemeler ve not: "1,5 porsiyon · Soğansız · Not: az pişmiş"
fn mods(l: &Value, with_note: bool) -> String {
    let mut p = vec![];
    if t(l, "por") { p.push(por_txt(f(l, "por"))); }
    if !arr(l, "v").is_empty() { p.push(join(l, "v", ", ")); }
    p.push(rm_text(l));
    if with_note && t(l, "note") { p.push(format!("Not: {}", s(l, "note"))); }
    p.into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")
}
/// HTML etiketlerini ve temel varlıkları temizler.
fn plain(x: &str) -> String {
    let mut o = String::new();
    let mut in_tag = false;
    for c in x.chars() {
        match c { '<' => in_tag = true, '>' if in_tag => in_tag = false, _ if !in_tag => o.push(c), _ => {} }
    }
    o.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&")
}
fn or1(v: &Value, k: &str) -> f64 { let x = f(v, k); if x == 0.0 { 1.0 } else { x } }
fn pid(l: &Value) -> String { if t(l, "pid") { s(l, "pid") } else { s(l, "n") } }

fn by_id(o: Option<&Value>) -> IndexMap<String, &Value> {
    let mut m = IndexMap::new();
    if let Some(Value::Object(map)) = o { for c in map.values() { if t(c, "id") { m.insert(s(c, "id"), c); } } }
    m
}
fn list_id(a: &[Value]) -> IndexMap<String, &Value> {
    let mut m = IndexMap::new();
    for c in a { if t(c, "id") { m.insert(s(c, "id"), c); } }
    m
}
fn line_key(l: &Value) -> String {
    let mut r: Vec<String> = arr(l, "rm").iter().map(|x| js_str(Some(x))).collect();
    r.sort();
    [pid(l), js_num(or1(l, "por")), s(l, "note"), join(l, "v", "|"), r.join("|")].join("\u{1}")
}
struct Q<'a> { l: &'a Value, q: f64, by: String }
fn qty_map(lines: &[Value]) -> IndexMap<String, Q<'_>> {
    let mut m: IndexMap<String, Q> = IndexMap::new();
    for l in lines {
        let e = m.entry(line_key(l)).or_insert(Q { l, q: 0.0, by: String::new() });
        e.q += f(l, "qty");
        e.by = s(l, "by");   // yeni adet sona eklenir: son satırı ekleyen
    }
    m
}

/// key → olaylar.
pub fn extract(key: &str, prev: &Value, next: &Value, src: &str) -> Vec<Ev> {
    if !prev.is_object() || !next.is_object() { return vec![]; }
    match key {
        "renstek-pos-v1" => pos(prev, next, src),
        "renstek-pms-v1" => pms(prev, next),
        _ => vec![],
    }
}

/* ---------------- Renstek POS / POSM ---------------- */
fn pos(p: &Value, n: &Value, src: &str) -> Vec<Ev> {
    let mut out: Vec<Ev> = vec![];
    // kapanınca kaldırılan geçici masaların adı önceki halden bulunur
    let mut tables: HashMap<String, &Value> = HashMap::new();
    for x in arr(p, "tables").iter().chain(arr(n, "tables").iter()) { tables.insert(s(x, "id"), x); }
    let mut outlets: HashMap<String, String> = OUTLETS.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    for o in arr(n, "outlets") { outlets.insert(s(o, "id"), s(o, "n")); }   // sunucudaki kurulumdan gelen satış noktaları
    // ömür sorunlarını önlemek için ayrı bağlar
    let p_open = by_id(p.get("open"));
    let n_open = by_id(n.get("open"));
    let p_closed = list_id(arr(p, "checks"));
    let n_closed = list_id(arr(n, "checks"));

    // demo verisi yeniden oluşturulduysa / içe aktarıldıysa tek kayıt yaz
    let lost = p_closed.keys().filter(|id| !n_closed.contains_key(*id)).count();
    if lost > 0 && lost as f64 >= p_closed.len() as f64 / 2.0 {
        return vec![Ev { app: "pos".into(), kind: "reset".into(), text: "POS verileri sıfırlandı veya içe aktarıldı".into(),
            detail: format!("{} kapalı, {} açık adisyon", n_closed.len(), n_open.len()), ..Default::default() }];
    }
    let cashier = s(n, "staff");
    let posm = src == "renstek-posm";
    // telefondan (POSM) gelen değişiklik → masanın garsonu; kasadan (POS) gelen → kasiyer
    let actor = |c: &Value| if posm { s(c, "staff") } else { cashier.clone() };
    let tname = |id: &Value| -> String {
        let k = js_str(Some(id));
        match tables.get(&k) { Some(x) => s(x, "n"), None => k }
    };
    let place = |c: &Value| -> String {
        let oid = s(c, "outlet");
        let o = outlets.get(&oid).cloned().unwrap_or(oid);
        let wh = if t(c, "table") {
            match tables.get(&s(c, "table")) { Some(x) => s(x, "n"), None => if t(c, "tn") { s(c, "tn") } else { s(c, "table") } }
        } else if t(c, "room") { format!("Oda {}", s(c, "room")) } else { String::new() };
        [o, wh, s(c, "id")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")
    };
    let mut ev = |c: Option<&Value>, kind: &str, who: String, text: String, detail: String| {
        out.push(Ev { app: "pos".into(), kind: kind.into(), who, place: c.map(&place).unwrap_or_default(), text, detail,
            r#ref: c.map(|c| s(c, "id")).unwrap_or_default(), t: None });
    };
    let total = |c: &Value| -> f64 {
        let mut x: f64 = arr(c, "lines").iter().map(|l| f(l, "price") * f(l, "qty")).sum();
        if let Some(d) = c.get("disc").filter(|d| truthy(Some(d))) {
            x -= if s(d, "t") == "pct" { x * f(d, "v") / 100.0 } else { f(d, "v") };
        }
        x.max(0.0)
    };
    let pay_text = |ps: &[Value]| -> String {
        ps.iter().map(|p| {
            let pre = if t(p, "who") { format!("{}: ", s(p, "who")) } else if t(p, "part") { "Eşit pay · ".into() } else { String::new() };
            let body = match pay_name(&s(p, "m")) {
                Some(nm) => format!("{} {}{}", nm, fmt_money(f(p, "amt")),
                    if t(p, "room") { format!(" (Oda {}{})", s(p, "room"), if t(p, "guest") { format!(" · {}", s(p, "guest")) } else { String::new() }) } else { String::new() }),
                None => fmt_money(f(p, "amt")),
            };
            pre + &body
        }).collect::<Vec<_>>().join(", ")
    };
    let empty = json!({ "lines": [] });
    let line_changes = |pc: Option<&Value>, c: &Value, ev: &mut dyn FnMut(Option<&Value>, &str, String, String, String)| {
        let a = qty_map(arr(pc.unwrap_or(&empty), "lines"));
        let b = qty_map(arr(c, "lines"));
        let mut keys: Vec<&String> = a.keys().collect();
        for k in b.keys() { if !a.contains_key(k) { keys.push(k); } }
        let mut adds: Vec<(&Value, f64, String)> = vec![];
        let mut dels: Vec<(&Value, f64)> = vec![];
        for k in keys {
            let d = b.get(k).map(|x| x.q).unwrap_or(0.0) - a.get(k).map(|x| x.q).unwrap_or(0.0);
            if d > 0.0 { let x = &b[k]; adds.push((x.l, d, x.by.clone())); }
            if d < 0.0 { dels.push((a[k].l, -d)); }
        }
        // aynı ürün: bir yerden çıkıp aynı adette notla geri geldiyse → değişiklik
        let mut i = adds.len();
        while i > 0 {
            i -= 1;
            if let Some(j) = dels.iter().position(|x| pid(x.0) == pid(adds[i].0) && x.1 == adds[i].1) {
                let (oa, nb) = (dels[j].0, adds[i].0);
                let mut what: Vec<String> = vec![];
                if s(oa, "note") != s(nb, "note") { what.push(if t(nb, "note") { format!("Not: {}", s(nb, "note")) } else { "Not kaldırıldı".into() }); }
                let srt = |l: &Value| { let mut r: Vec<String> = arr(l, "rm").iter().map(|x| js_str(Some(x))).collect(); r.sort(); r.join("|") };
                if srt(oa) != srt(nb) { what.push(if !arr(nb, "rm").is_empty() { rm_text(nb) } else { "Tüm malzemelerle".into() }); }
                if join(oa, "v", "|") != join(nb, "v", "|") { what.push(if !arr(nb, "v").is_empty() { join(nb, "v", ", ") } else { "Çeşitsiz".into() }); }
                if or1(oa, "por") != or1(nb, "por") { what.push(por_txt(or1(nb, "por"))); }
                let who = if adds[i].2.is_empty() { actor(c) } else { adds[i].2.clone() };
                ev(Some(c), "note", who, format!("{}× {} değiştirildi", js_num(adds[i].1), s(nb, "n")), what.join(" · "));
                adds.remove(i);
                dels.remove(j);
            }
        }
        for (l, q, by) in adds {
            let who = if by.is_empty() { actor(c) } else { by };
            let det = [mods(l, true), fmt_money(q * f(l, "price"))].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
            ev(Some(c), "add", who, format!("{}× {} eklendi", js_num(q), s(l, "n")), det);
        }
        for (l, q) in dels { ev(Some(c), "remove", actor(c), format!("{}× {} çıkarıldı", js_num(q), s(l, "n")), mods(l, true)); }
    };

    // açılan adisyonlar ve açık adisyonlardaki değişiklikler
    for (id, c) in &n_open {
        let c: &Value = c;
        let pc = p_open.get(id).copied();
        match pc {
            None => {
                if p_closed.contains_key(id) { continue; }
                let det = [if t(c, "covers") { format!("{} kişi", s(c, "covers")) } else { String::new() },
                    if t(c, "guest") { format!("Misafir: {}", s(c, "guest")) } else { String::new() },
                    if s(c, "src") == "posm" { "Telefondan".into() } else { String::new() }]
                    .into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
                ev(Some(c), "open", s(c, "staff"), if s(c, "outlet") == "rs" { "Oda servisi siparişi açıldı".into() } else { "Masa açıldı".into() }, det);
            }
            Some(pc) => {
                if pc.get("table") != c.get("table") {
                    let a = if t(pc, "table") { tname(&pc["table"]) } else { "—".into() };
                    let b = if t(c, "table") { tname(&c["table"]) } else { "—".into() };
                    ev(Some(c), "move", actor(c), format!("Masa taşındı: {} → {}", a, b), String::new());
                }
                if pc.get("staff") != c.get("staff") {
                    let d = |x: &Value| if t(x, "staff") { s(x, "staff") } else { "—".into() };
                    ev(Some(c), "staff", s(c, "staff"), format!("Masa devralındı: {} → {}", d(pc), d(c)), String::new());
                }
                if f(pc, "covers") != f(c, "covers") { ev(Some(c), "covers", actor(c), format!("Kişi sayısı: {} → {}", js_num(f(pc, "covers")), js_num(f(c, "covers"))), String::new()); }
            }
        }
        line_changes(pc, c, &mut ev);
        if let Some(pc) = pc {
            let pl = arr(pc, "lines");
            let sent: Vec<&Value> = arr(c, "lines").iter().enumerate().filter(|(i, l)| t(l, "sent") && pl.get(*i).map(|q| !t(q, "sent") && pid(q) == pid(l)).unwrap_or(false)).map(|(_, l)| l).collect();
            if !sent.is_empty() {
                let who = if posm { sent.iter().map(|l| s(l, "by")).filter(|x| !x.is_empty()).last().unwrap_or_else(|| s(c, "staff")) } else { cashier.clone() };
                let det = sent.iter().map(|l| { let m = mods(l, true); format!("{}× {}{}", s(l, "qty"), s(l, "n"), if m.is_empty() { String::new() } else { format!(" ({})", m) }) }).collect::<Vec<_>>().join(", ");
                ev(Some(c), "send", who, "Mutfağa / bara gönderildi".into(), det);
            }
            if !t(pc, "bill") && t(c, "bill") { ev(Some(c), "bill", s(c, "staff"), "Hesap istendi".into(), fmt_money(total(c))); }
            if t(pc, "bill") && !t(c, "bill") { ev(Some(c), "bill", s(c, "staff"), "Hesap isteği kaldırıldı".into(), String::new()); }
            let dn = |x: &Value| x.get("disc").filter(|d| truthy(Some(d))).cloned().unwrap_or(Value::Null);
            if dn(pc) != dn(c) {
                let d = dn(c);
                let txt = if truthy(Some(&d)) { format!("İndirim: {}", if s(&d, "t") == "pct" { format!("%{}", s(&d, "v")) } else { fmt_money(f(&d, "v")) }) } else { "İndirim kaldırıldı".into() };
                ev(Some(c), "discount", actor(c), txt, String::new());
            }
            let pays = arr(c, "pays");
            let np = pays.get(arr(pc, "pays").len().min(pays.len())..).unwrap_or(&[]);
            if !np.is_empty() { ev(Some(c), "pay", actor(c), "Kısmi ödeme alındı".into(), pay_text(np)); }
        }
    }
    // kapanan adisyonlar
    for (id, c) in &n_closed {
        let c: &Value = c;
        match p_closed.get(id) {
            None => {
                let was = p_open.get(id).copied();
                if let Some(w) = was { line_changes(Some(w), c, &mut ev); }
                if t(c, "void") {
                    let ls = arr(c, "lines").iter().map(|l| format!("{}× {}", s(l, "qty"), s(l, "n"))).collect::<Vec<_>>().join(", ");
                    ev(Some(c), "void", actor(c), "Adisyon iptal edildi".into(), format!("{} · {}", fmt_money(total(c)), ls));
                } else {
                    let pays = arr(c, "pays");
                    let from = was.map(|w| arr(w, "pays").len()).unwrap_or(0).min(pays.len());
                    let np = &pays[from..];
                    ev(Some(c), "close", actor(c), format!("Hesap kapatıldı · {}", fmt_money(total(c))), pay_text(if np.is_empty() { pays } else { np }));
                }
            }
            Some(pc) => { if !t(pc, "void") && t(c, "void") { ev(Some(c), "void", actor(c), "Kapalı adisyon iptal edildi".into(), fmt_money(total(c))); } }
        }
    }
    // açıkken kaybolan (ödeme/iptal olmadan silinen) adisyonlar
    for (id, c) in &p_open {
        if !n_open.contains_key(id) && !n_closed.contains_key(id) { ev(Some(c), "void", actor(c), "Boş adisyon kapatıldı".into(), String::new()); }
    }
    // gün içinde eklenen ek masalar
    let pt: HashSet<String> = arr(p, "tables").iter().map(|x| s(x, "id")).collect();
    for tb in arr(n, "tables") {
        if !t(tb, "extra") || pt.contains(&s(tb, "id")) { continue; }
        let c = n.get("open").and_then(|o| o.as_object()).and_then(|o| o.values().find(|x| x.get("table") == tb.get("id")));
        let who = if posm { c.map(|c| s(c, "staff")).unwrap_or_default() } else { cashier.clone() };
        let pseudo = json!({ "outlet": tb.get("outlet"), "table": tb.get("id") });
        let det = format!("{} kişilik{}", s(tb, "seats"), if t(tb, "temp") { " · geçici, hesap kapanınca kalkar" } else { "" });
        ev(Some(&pseudo), "table", who, format!("Ek masa eklendi: {}", s(tb, "n")), det);
    }
    // menü
    let pp: HashMap<String, &Value> = arr(p, "prods").iter().map(|x| (s(x, "id"), x)).collect();
    let migrating = !t(p, "optsV") && t(n, "optsV");
    for pr in arr(n, "prods") {
        let Some(o) = pp.get(&s(pr, "id")) else { ev(None, "menu", cashier.clone(), format!("Menüye eklendi: {}", s(pr, "n")), fmt_money(f(pr, "price"))); continue; };
        if f(o, "price") != f(pr, "price") { ev(None, "menu", cashier.clone(), format!("Fiyat değişti: {}", s(pr, "n")), format!("{} → {}", fmt_money(f(o, "price")), fmt_money(f(pr, "price")))); }
        if s(o, "n") != s(pr, "n") { ev(None, "menu", cashier.clone(), format!("Ürün adı değişti: {} → {}", s(o, "n"), s(pr, "n")), String::new()); }
        if o.get("on") != pr.get("on") { ev(None, "menu", cashier.clone(), format!("{} {}", s(pr, "n"), if t(pr, "on") { "satışa açıldı" } else { "satıştan kaldırıldı" }), String::new()); }
        if migrating { continue; }   // v1.0.2 geçişi: hazır seçenekler ilk açılışta eklenir, kayda yazılmaz
        if join(o, "vars", "|") != join(pr, "vars", "|") || or1(o, "pick") != or1(pr, "pick") {
            let d = if !arr(pr, "vars").is_empty() { format!("{}{}", join(pr, "vars", ", "), if f(pr, "pick") > 1.0 { format!(" (en fazla {})", s(pr, "pick")) } else { String::new() }) } else { "Çeşit yok".into() };
            ev(None, "menu", cashier.clone(), format!("Çeşitler değişti: {}", s(pr, "n")), d);
        }
        if join(o, "ing", "|") != join(pr, "ing", "|") {
            ev(None, "menu", cashier.clone(), format!("Malzemeler değişti: {}", s(pr, "n")), if !arr(pr, "ing").is_empty() { join(pr, "ing", ", ") } else { "Malzeme listesi yok".into() });
        }
    }
    if p.get("staff") != n.get("staff") && t(n, "staff") { ev(None, "staff", s(n, "staff"), "Kasada oturum açıldı".into(), if t(p, "staff") { format!("Önceki: {}", s(p, "staff")) } else { String::new() }); }
    if p.get("shift") != n.get("shift") && t(p, "shift") && t(n, "shift") { ev(None, "shift", cashier.clone(), "Gün sonu (Z raporu) alındı".into(), String::new()); }
    drop(ev);
    out
}

/* ---------------- Renstek PMS ---------------- */
fn pms(p: &Value, n: &Value) -> Vec<Ev> {
    let pr: HashSet<String> = arr(p, "res").iter().map(|r| s(r, "id")).collect();
    let nr: HashSet<String> = arr(n, "res").iter().map(|r| s(r, "id")).collect();
    let lost = pr.iter().filter(|id| !nr.contains(*id)).count();
    if lost > 0 && lost as f64 >= pr.len() as f64 / 2.0 {
        return vec![Ev { app: "pms".into(), kind: "reset".into(), text: "PMS verileri sıfırlandı veya içe aktarıldı".into(), detail: format!("{} rezervasyon", nr.len()), ..Default::default() }];
    }
    let last = arr(p, "log").iter().map(|l| f(l, "t")).fold(0.0, f64::max);
    let mut logs: Vec<&Value> = arr(n, "log").iter().filter(|l| f(l, "t") > last).collect();
    logs.sort_by(|a, b| f(a, "t").partial_cmp(&f(b, "t")).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<Ev> = logs.into_iter().map(|l| Ev { app: "pms".into(), kind: if t(l, "icon") { s(l, "icon") } else { "pms".into() },
        text: plain(&s(l, "msg")), t: Some(f(l, "t") as i64), ..Default::default() }).collect();
    // POS'tan odaya yazılan harcamalar (folyo)
    let pres: HashMap<String, &Value> = arr(p, "res").iter().map(|r| (s(r, "id"), r)).collect();
    let outlets: HashMap<&str, &str> = OUTLETS.iter().copied().collect();
    for r in arr(n, "res") {
        let a = pres.get(&s(r, "id")).map(|x| arr(x, "folio").len()).unwrap_or(0);
        let b = arr(r, "folio");
        for fo in b.iter().skip(a) {
            let on = s(fo, "outlet");
            let det = [outlets.get(on.as_str()).map(|x| x.to_string()).unwrap_or(on), s(fo, "check"), fmt_money(f(fo, "amt"))]
                .into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
            out.push(Ev { app: "pms".into(), kind: "folio".into(), place: format!("Oda {}", s(r, "room")), text: format!("Odaya yazıldı: {}", s(r, "guest")), detail: det, r#ref: s(r, "id"), ..Default::default() });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn suffix() {
        assert_eq!(siz("Soğan"), "soğansız");
        assert_eq!(siz("Turşu"), "turşusuz");
        assert_eq!(siz("Mayonez"), "mayonezsiz");
        assert_eq!(siz("Ketçap"), "ketçapsız");
        assert_eq!(por_txt(1.5), "1,5 porsiyon");
        assert_eq!(por_txt(0.5), "Yarım porsiyon");
    }
    #[test]
    fn pos_basic() {
        let p = json!({ "staff": "Mert", "tables": [{ "id": "rest-S1", "n": "S1" }], "open": {}, "checks": [] });
        let n = json!({ "staff": "Mert", "tables": [{ "id": "rest-S1", "n": "S1" }], "checks": [],
            "open": { "rest-S1": { "id": "A1", "outlet": "rest", "table": "rest-S1", "covers": 2, "staff": "Mert", "lines": [{ "pid": "p1", "n": "Köfte", "price": 680, "qty": 2, "por": 1.5 }] } } });
        let e = extract("renstek-pos-v1", &p, &n, "");
        assert_eq!(e[0].text, "Masa açıldı");
        assert_eq!(e[0].place, "Restoran · S1 · A1");
        assert_eq!(e[1].text, "2× Köfte eklendi");
        assert_eq!(e[1].detail, "1,5 porsiyon · ₺1.360");
    }
}
