//! Sunucunun ana sayfası: uygulamalar, kurulum, bağlantı adresleri, veriler.
use crate::util::*;
use crate::*;
use axum::response::Response;

const SETUP_ICON: &str = r#"<svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/><path d="M14 17.5h7M17.5 14v7"/></svg>"#;
const LOG_ICON: &str = r#"<svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z"/><path d="M14 3v6h6M8 13h8M8 17h5"/></svg>"#;

fn tr_time(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms).map(|d| d.with_timezone(&chrono::Local).format("%d.%m.%Y %H:%M:%S").to_string()).unwrap_or_default()
}

pub fn page(st: &AppState, host: Option<&str>) -> Response {
    let port = st.cfg.port;
    let ips = lan_addresses();
    let (docs, ls, su, ret) = { let db = st.db(); (meta(&db), log_stats(&db), setup_info(&db), retention(&db)) };
    let biz = match su.biz.as_str() { "hotel" => "Otel", "rest" => "Restoran / kafe", "both" => "Otel + restoran", _ => "" };
    let setup_card = if su.done {
        format!(r#"<a class="app" href="/kurulum" style="margin-top:16px"><span class="lg">{SETUP_ICON}</span><span><b>İşletme kurulumu</b><small>{} · {} · katlar, masalar ve personeli düzenle</small></span></a>"#,
            esc(if su.name.is_empty() { "İşletme" } else { &su.name }), biz)
    } else {
        format!(r#"<a class="app setup" href="/kurulum"><span class="lg">{SETUP_ICON}</span><span><b>Kurulum modu: işletmenizi tasarlayın</b><small>Otel katlarını blok blok çizin, satış noktalarını, masaları ve garsonları ekleyin. Kurulum bitene kadar uygulamalar demo verilerle açılır.</small></span><span class="go">Başla →</span></a>"#)
    };
    let host = host.map(|h| h.to_string()).unwrap_or_else(|| format!("localhost:{port}"));
    let app_rows: String = APPS.iter().map(|(id, n)| {
        let dir = st.cfg.apps_dir.join(id);
        let ok = dir.join("index.html").exists();
        format!(r#"<a class="app" href="/{id}/"><img src="/{id}/assets/icon.svg" alt=""><span><b>{}</b><small>{}</small></span></a>"#, esc(n),
            if ok { format!("http://{}/{id}/", esc(&host)) } else { format!("Klasör bulunamadı: {}", esc(&dir.display().to_string())) })
    }).collect();
    let addr_rows = if ips.is_empty() { "Ağ adresi bulunamadı".to_string() } else { ips.iter().map(|ip| format!("<div>http://{}:{port}/</div>", esc(ip))).collect() };
    let doc_rows = if docs.is_empty() { "Henüz veri yok. Bir uygulamayı açınca demo veri oluşturulur.".to_string() } else {
        format!("<table>{}</table>", docs.iter().map(|d| format!(r#"<tr><td>{}</td><td>sürüm {}</td><td class="r">{} KB · {}</td></tr>"#, esc(&d.key), d.version, (d.size as f64 / 1024.0).round(), tr_time(d.updated))).collect::<String>())
    };
    let licensed = crate::license::state(&st.db()).licensed;
    let host_name = gethostname::gethostname().to_string_lossy().to_string();
    let dl = downloads_card(st);
    let html = format!(r##"<!DOCTYPE html><html lang="tr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Renstek Server</title><link rel="icon" href="/assets/icon.svg"><link rel="apple-touch-icon" href="/assets/icon-180.png"><meta name="theme-color" content="#F26B1F"><link href="https://fonts.googleapis.com/css2?family=Inter:wght@400..700&family=Space+Grotesk:wght@600&display=swap" rel="stylesheet">
<style>:root{{color-scheme:light dark}}body{{margin:0;font-family:Inter,system-ui,-apple-system,'Segoe UI',sans-serif;background:#f7f8fa;color:#111827}}
@media (prefers-color-scheme:dark){{body{{background:#0d1117;color:#e6e9ef}}.card,.app{{background:#141a22!important;border-color:#242c38!important}}small,.m{{color:#97a0ae!important}}.app .lg{{background:#3a1f0e;color:#ff8a3d}}}}
main{{max-width:640px;margin:0 auto;padding:32px 18px}}.hd{{display:flex;align-items:center;gap:14px}}.hd img{{width:52px;height:52px}}h1{{font-family:"Space Grotesk",Inter,system-ui,sans-serif;font-size:26px;font-weight:600;margin:0;letter-spacing:-.025em}}h1 span{{color:#F26B1F}}.m{{color:#5b6472;font-size:14px;margin:4px 0 22px}}
.app{{display:flex;gap:12px;align-items:center;padding:12px;border:1px solid #e3e7ed;border-radius:10px;background:#fff;text-decoration:none;color:inherit;margin-bottom:8px}}
.app img,.app .lg{{width:40px;height:40px;border-radius:9px;flex:none}}.app .lg{{display:grid;place-items:center;background:#fff0e6;color:#e05a0c}}.app b{{display:block}}.app small{{color:#5b6472;font-size:12.5px}}
.card{{border:1px solid #e3e7ed;border-radius:10px;background:#fff;padding:14px 16px;margin-top:16px;font-size:14px}}.card h2{{font-size:13px;margin:0 0 8px;text-transform:uppercase;letter-spacing:.05em;color:#5b6472}}
table{{width:100%;border-collapse:collapse;font-size:13px}}td{{padding:5px 0;border-top:1px solid rgba(127,127,127,.2)}}td.r{{text-align:right}}
.app.setup{{border:1.5px solid #F26B1F;background:#fff7f1;margin-bottom:22px}}.app.setup .go{{margin-left:auto;color:#e05a0c;font-weight:600;white-space:nowrap}}@media (prefers-color-scheme:dark){{.app.setup{{background:#24160d!important;border-color:#F26B1F!important}}}}
.dl{{display:flex;flex-wrap:wrap;gap:8px;margin-top:4px}}.dl a{{display:inline-flex;align-items:center;gap:6px;padding:8px 12px;border-radius:8px;border:1px solid #F26B1F;color:#e05a0c;font-weight:600;text-decoration:none;font-size:13.5px}}
.dot{{display:inline-block;width:8px;height:8px;border-radius:50%;background:#15803d;margin-right:6px}}a.btn{{display:inline-block;margin-top:10px;color:#e05a0c;font-weight:600}}</style></head>
<body><main>{setup_top}<div class="hd"><img src="/assets/icon.svg" alt=""><div><h1>renstek <span>server</span></h1><p class="m" style="margin:2px 0 0"><span class="dot"></span>Çalışıyor · v{ver} · <span id="cl">{clients}</span> bağlı cihaz</p></div></div><div style="height:22px"></div>
{app_rows}{setup_bottom}
<div class="card"><h2>Bu ağdan bağlanmak için</h2>{addr_rows}<div class="m" style="margin:6px 0 0">Telefon ve bilgisayarlar bu sunucuyla aynı ağda (Wi-Fi veya kablo) olmalı. Renstek uygulamalarında (Android, Windows) sunucu adresi olarak bunlardan birini girin.</div></div>
{lic}
{dl}
{upd}
<a class="app" href="/kayitlar" style="margin-top:16px"><span class="lg">{LOG_ICON}</span><span><b>İşlem kayıtları</b><small>{log_count} kayıt · saklama: {ret_name} · kim, ne zaman, ne sipariş etti</small></span></a>
<div class="card"><h2>Sunucu</h2>{host_name} · {platform} · Rust<div class="m" style="margin:6px 0 0">Veriler: {data_dir}</div></div>
<div class="card"><h2>Veriler</h2>{doc_rows}
{backup_link}</div></main>
<script>new EventSource('/api/events?app=home').addEventListener('clients',e=>{{document.getElementById('cl').textContent=JSON.parse(e.data).count}});</script></body></html>"##,
        upd = update_card(su.has_pass),
        lic = license_card(st, su.has_pass),
        backup_link = if licensed { r#"<a class="btn" href="/api/backup">Yedeği indir (JSON)</a>"# } else { r#"<div class="m" style="margin:10px 0 0">Demo sürümde yedek indirme kapalı. Sunucu her saat kendi içinde yedek alır.</div>"# },
        setup_top = if su.done { String::new() } else { setup_card.clone() },
        setup_bottom = if su.done { setup_card } else { String::new() },
        ver = VERSION, clients = st.clients(), log_count = group(ls.count.max(0) as u64), ret_name = retention_name(ret),
        host_name = esc(&host_name), platform = esc(&platform()), data_dir = esc(&st.cfg.data_dir.display().to_string()));
    let mut r = Response::new(html.into());
    r.headers_mut().insert(axum::http::header::CONTENT_TYPE, axum::http::HeaderValue::from_static(HTML_T));
    r.headers_mut().insert(axum::http::header::CACHE_CONTROL, axum::http::HeaderValue::from_static("no-store"));
    r
}

/* ---------- cihaz uygulamaları (Android APK, Windows kurulumları) ----------
   update.sh / kurulum betikleri GitHub Releases'teki dosyaları <veri>/downloads klasörüne indirir;
   telefon ve bilgisayarlar internete çıkmadan sunucudan indirebilir. */
fn downloads_dir(st: &AppState) -> std::path::PathBuf { st.cfg.data_dir.join("downloads") }
fn download_files(st: &AppState) -> Vec<(String, u64)> {
    let mut v: Vec<(String, u64)> = std::fs::read_dir(downloads_dir(st)).map(|r| r.filter_map(|e| e.ok())
        .filter_map(|e| { let n = e.file_name().to_string_lossy().to_string(); let m = e.metadata().ok()?; (m.is_file() && !n.starts_with('.') && kind(&n).is_some()).then_some((n, m.len())) })
        .collect()).unwrap_or_default();
    v.sort();
    v
}
/// Dosya adından (gövde, platform, ekranda yazan işletim sistemi)
fn kind(n: &str) -> Option<(&str, &'static str, &'static str)> {
    const K: [(&str, &str, &str); 7] = [
        ("-setup.exe", "windows", "Windows"), (".msi", "windows", "Windows"), (".apk", "android", "Android"),
        ("-macos.dmg", "macos", "macOS"), (".dmg", "macos", "macOS"),
        ("-linux.AppImage", "linux", "Linux (AppImage)"), ("-linux.deb", "linux-deb", "Linux (deb)"),
    ];
    K.iter().find_map(|(suf, p, os)| n.strip_suffix(suf).map(|stem| (stem, *p, *os)))
}
fn label(n: &str) -> String {
    let short = n.strip_prefix("renstek-").and_then(|r| r.split('-').next()).unwrap_or("");
    let os = kind(n).map(|k| k.2).unwrap_or("");
    let name = match short { "launcher" => "Launcher".to_string(), "announce" => "Announce".to_string(), x => x.to_uppercase() };
    format!("Renstek {name} · {os}")
}
fn downloads_card(st: &AppState) -> String {
    let files = download_files(st);
    if files.is_empty() {
        return r#"<div class="card"><h2>Cihaz uygulamaları</h2><div class="m" style="margin:0">Telefon (Android) ve bilgisayar (Windows, macOS, Linux) uygulamaları henüz indirilmedi. Aşağıdaki <b>Güncelleme</b> kartından <b>Şimdi güncelle</b>'ye basınca buraya gelir; ya da GitHub'daki Releases sayfasından indirin.</div></div>"#.into();
    }
    // Launcher varsa en üstte tek büyük düğme: diğer Windows uygulamalarını o kurar
    let launcher = files.iter().rev().find(|(n, _)| n.starts_with("renstek-launcher-") && n.ends_with("-setup.exe")).map(|(n, sz)| format!(
        r#"<a class="ub" style="display:block;text-align:center;text-decoration:none;padding:13px" href="/indir/{}">Renstek Launcher'ı indir (Windows · {:.0} MB)</a><div class="m" style="margin:8px 0 14px">PMS, POS ve Announce'u kurar, açar ve günceller. Aşağıdaki dosyalar tek tek kurmak isteyenler içindir.</div>"#, esc(n), *sz as f64 / 1048576.0)).unwrap_or_default();
    format!(r#"<div class="card"><h2>Cihaz uygulamaları</h2>{launcher}<div class="dl">{}</div><div class="m" style="margin:8px 0 0">Telefona APK kurarken bir kerelik "bilinmeyen kaynaklara izin ver" onayı istenir; macOS ilk açılışta uygulamaya sağ tıklayıp <b>Aç</b> demek gerekir. Uygulama açılınca sunucu adresini girin ya da <b>Ağda ara</b>'ya dokunun.</div></div>"#,
        files.iter().filter(|(n, _)| !n.starts_with("renstek-launcher-")).map(|(n, sz)| format!(r#"<a href="/indir/{}">⬇ {} <small>{:.0} MB</small></a>"#, esc(n), label(n), *sz as f64 / 1048576.0)).collect::<String>())
}
/* ---------- lisans kartı: demo durumu, sunucu kimliği, lisans kodu girişi ---------- */
fn license_card(st: &AppState, has_pass: bool) -> String {
    let l = crate::license::state(&st.db());
    let status = if l.licensed {
        format!(r#"<span class="dot"></span><b>Tam sürüm</b> · {}"#, esc(&l.holder))
    } else if l.expired {
        r#"<b class="nv">Demo süresi doldu</b> · kayıtlar görüntülenebilir, yeni kayıt girilemez"#.to_string()
    } else {
        format!(r#"<b class="nv">Demo sürüm</b> · {} gün kaldı · en fazla {} oda, {} masa, {} personel, {} cihaz"#, l.left, crate::license::MAX_ROOMS, crate::license::MAX_TABLES, crate::license::MAX_STAFF, crate::license::MAX_DEVICES)
    };
    let form = if l.licensed { String::new() } else { format!(r##"<div class="m" style="margin:8px 0 0">{contact} Satın aldığınızda size bu sunucunun kimliğine özel bir lisans kodu verilir.</div>
<details style="margin-top:10px"><summary style="cursor:pointer;color:#e05a0c;font-weight:600">Lisans kodu gir</summary>
<textarea id="lc" rows="3" placeholder="RNSTK-…" style="width:100%;box-sizing:border-box;margin-top:8px;font:12.5px ui-monospace,Menlo,Consolas,monospace;padding:8px;border-radius:8px;border:1px solid #d0d6de;background:transparent;color:inherit"></textarea>
<button id="lb" class="ub" style="margin-top:8px">Etkinleştir</button> <span id="lm" class="m"></span></details>
<script>(()=>{{const $=i=>document.getElementById(i);$('lb').onclick=()=>{{let h={{'Content-Type':'application/json'}};if({has_pass}){{const p=prompt('Yönetici şifresi');if(p===null)return;h['X-Renstek-Admin']=encodeURIComponent(p)}}
$('lm').textContent='Doğrulanıyor…';fetch('/api/license',{{method:'POST',headers:h,body:JSON.stringify({{code:$('lc').value}})}}).then(r=>r.json().then(j=>{{if(r.ok){{$('lm').textContent='✓ Etkinleştirildi';setTimeout(()=>location.reload(),800)}}else $('lm').innerHTML='<span class="nv">'+(j.error||'Olmadı').replace(/[<>&]/g,'')+'</span>'}})).catch(()=>{{$('lm').textContent='Sunucuya ulaşılamadı'}})}}}})()</script>"##,
        contact = esc(crate::license::CONTACT)) };
    format!(r#"<div class="card"><h2>Lisans</h2>{status}<div class="m" style="margin:6px 0 0">Sunucu kimliği: <b style="font-family:ui-monospace,Menlo,Consolas,monospace;letter-spacing:.04em;color:inherit">{id}</b></div>{form}</div>"#, id = esc(&l.id))
}

/* ---------- güncelleme kartı: sunucu, web uygulamaları ve cihaz kurulumları tek düğmeyle ---------- */
fn update_card(has_pass: bool) -> String {
    format!(r##"<div class="card" id="up"><h2>Güncelleme</h2><div id="upt" class="m" style="margin:0">Denetleniyor…</div><div id="upl" class="m" style="margin:6px 0 0;font:12.5px/1.5 ui-monospace,Menlo,Consolas,monospace;white-space:pre-wrap"></div>
<div style="display:flex;gap:8px;flex-wrap:wrap;margin-top:10px"><button id="upb" class="ub" hidden>Şimdi güncelle</button><button id="upc" class="ub o">Güncellemeleri denetle</button></div>
<div class="m" style="margin:8px 0 0">Sunucu programı, PMS · PMSM · POS · POSM · Menu ve cihaz uygulamaları GitHub'dan indirilir; veriler korunur. Güncellemeden sonra açık ekranlarda <b>Yenile</b>, masaüstü ve Android uygulamalarında <b>Güncelle</b> bildirimi çıkar.</div></div>
<style>.ub{{border:0;border-radius:8px;background:#F26B1F;color:#fff;font:600 13.5px Inter,system-ui,sans-serif;padding:9px 14px;cursor:pointer}}.ub.o{{background:none;color:#e05a0c;border:1px solid #F26B1F}}.ub:disabled{{opacity:.5;cursor:default}}.nv{{color:#e05a0c;font-weight:600}}</style>
<script>(()=>{{const PASS={has_pass},$=i=>document.getElementById(i),T=$('upt'),L=$('upl'),B=$('upb'),C=$('upc');
const e=s=>String(s??'').replace(/[&<>"]/g,c=>({{'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}})[c]);
let start=null,timer=null;
function show(d){{
  const c=d.check, run=d.running;
  L.textContent=(d.log||[]).join('\n');
  if(run){{T.innerHTML='Güncelleniyor…';B.hidden=true;C.disabled=true;return}}
  C.disabled=false;
  if(d.result){{T.innerHTML=d.result.ok?'✓ '+e(d.result.msg):'<span class="nv">'+e(d.result.msg)+'</span>'}}
  else if(!c){{T.textContent='v'+d.current}}
  else if(c.error){{T.innerHTML='v'+e(d.current)+' · <span class="nv">'+e(c.error)+'</span>'}}
  else{{const n=[];if(c.server.update)n.push('Sunucu v'+e(c.server.latest));(c.apps||[]).forEach(a=>{{if(a.update)n.push(e(a.name.replace('Renstek ',''))+' v'+e(a.latest))}});
    T.innerHTML=n.length?'<span class="nv">Yeni sürüm var:</span> '+n.join(' · '):'✓ Her şey güncel · sunucu v'+e(d.current)+' · son denetim '+new Date(c.time).toLocaleTimeString('tr-TR',{{hour:'2-digit',minute:'2-digit'}});
    B.hidden=!n.length}}
}}
const load=q=>fetch('/api/update'+(q||''),{{cache:'no-store'}}).then(r=>r.json()).then(show).catch(()=>{{T.textContent='Durum alınamadı'}});
function poll(){{clearTimeout(timer);timer=setTimeout(()=>fetch('/api/update',{{cache:'no-store'}}).then(r=>r.json()).then(d=>{{
  show(d);
  if(d.running&&d.result&&d.result.ok){{T.innerHTML='Sunucu yeniden başlatılıyor…';waitRestart();return}}
  if(d.running)poll()}}).catch(poll),1200)}}
function waitRestart(){{setTimeout(()=>fetch('/api/health',{{cache:'no-store'}}).then(r=>r.json()).then(h=>{{if(h.version!==start)location.reload();else waitRestart()}}).catch(waitRestart),1500)}}
C.onclick=()=>{{T.textContent='GitHub denetleniyor…';C.disabled=true;load('?check=1')}};
B.onclick=()=>{{let h={{}};if(PASS){{const p=prompt('Yönetici şifresi');if(p===null)return;h['X-Renstek-Admin']=encodeURIComponent(p)}}
  B.disabled=true;fetch('/api/health').then(r=>r.json()).then(x=>{{start=x.version}}).catch(()=>{{}}).then(()=>fetch('/api/update',{{method:'POST',headers:h}})).then(r=>r.json().then(j=>{{
    B.disabled=false;if(!r.ok){{T.innerHTML='<span class="nv">'+e(j.error||'Başlatılamadı')+'</span>';return}}T.textContent='Güncelleniyor…';B.hidden=true;poll()}}))}};
load().then(()=>fetch('/api/update',{{cache:'no-store'}}).then(r=>r.json()).then(d=>{{if(d.running){{start=d.current;poll()}}}}).catch(()=>{{}}));
}})()</script>"##)
}
const URL_SET: &percent_encoding::AsciiSet = &percent_encoding::CONTROLS.add(b' ').add(b'"').add(b'#').add(b'%').add(b'?').add(b'/').add(b'\\');
/// Uygulamaların güncelleme denetimi için: indirilebilir sürümler
/// [{"app":"posm","version":"1.3.0","platform":"android","file":"…","url":"/indir/…","size":…}]
pub fn apps_json(st: &AppState) -> serde_json::Value {
    let list: Vec<serde_json::Value> = download_files(st).into_iter().filter_map(|(n, size)| {
        let (stem, platform, _) = kind(&n)?;
        let rest = stem.strip_prefix("renstek-")?;
        let (app, ver) = rest.split_once('-')?;
        if ver.is_empty() || !ver.chars().all(|c| c.is_ascii_digit() || c == '.') { return None; }
        let url = format!("/indir/{}", percent_encoding::utf8_percent_encode(&n, URL_SET));
        Some(serde_json::json!({ "app": app, "version": ver, "platform": platform, "file": n, "url": url, "size": size }))
    }).collect();
    serde_json::Value::Array(list)
}
pub async fn download(st: &AppState, path: &str) -> Option<Response> {
    let name = path.strip_prefix("/indir/")?;
    let name = percent_encoding::percent_decode_str(name).decode_utf8_lossy().to_string();
    if !download_files(st).iter().any(|(n, _)| *n == name) { let mut r = Response::new("Bulunamadı".into()); *r.status_mut() = axum::http::StatusCode::NOT_FOUND; return Some(r); }
    let file = tokio::fs::File::open(downloads_dir(st).join(&name)).await.ok()?;
    let len = file.metadata().await.ok()?.len();
    let body = axum::body::Body::from_stream(tokio_util::io::ReaderStream::new(file));   // büyük dosyalar belleğe alınmadan gönderilir
    let mut r = Response::new(body);
    let h = r.headers_mut();
    h.insert(axum::http::header::CONTENT_TYPE, axum::http::HeaderValue::from_static(if name.ends_with(".apk") { "application/vnd.android.package-archive" } else { "application/octet-stream" }));
    h.insert(axum::http::header::CONTENT_LENGTH, len.into());
    if let Ok(v) = axum::http::HeaderValue::from_str(&format!("attachment; filename=\"{}\"", name.replace('"', ""))) { h.insert(axum::http::header::CONTENT_DISPOSITION, v); }
    Some(r)
}
