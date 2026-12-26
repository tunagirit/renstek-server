//! Kendi kendine güncelleme: ana sayfadaki "Güncelle" düğmesi sunucu programını, web uygulamalarını
//! (PMS, PMSM, POS, POSM) ve cihaz uygulamalarının kurulum dosyalarını GitHub'daki son sürüme getirir.
//! Windows, Linux (Raspberry Pi), macOS ve Android/Termux'ta aynı şekilde çalışır; indirme için
//! sistemdeki curl ve tar kullanılır (Windows 10/11, macOS ve Linux'ta hazır gelir).
//! Verilere (veritabanı, yedekler) dokunulmaz.
use crate::*;
use sha2::Digest;
use std::process::Command;
use std::sync::LazyLock;
use std::time::Duration;

const OWNER: &str = "tunagirit";
const REPOS: [&str; 6] = ["renstek-server", "renstek-pms", "renstek-pmsm", "renstek-pos", "renstek-posm", "renstek-menu"];
/// Web sayfası olmayan, yalnızca cihaza kurulan uygulamalar
const DEVICE_ONLY: [(&str, &str); 2] = [("renstek-launcher", "Renstek Launcher"), ("renstek-announce", "Renstek Announce")];
const CHECK_EVERY_MS: i64 = 6 * 3600 * 1000;

#[derive(Default)]
struct Upd { running: bool, log: Vec<String>, result: Option<(bool, String)>, check: Option<Value>, checked: i64 }
static U: LazyLock<Mutex<Upd>> = LazyLock::new(|| Mutex::new(Upd::default()));
/// Çalışan programın yolu: açılışta alınır (Linux'ta dosya değiştirildikten sonra current_exe "(deleted)" döndürür)
static EXE: LazyLock<Option<PathBuf>> = LazyLock::new(|| std::env::current_exe().ok());

/// Açılışta: program yolunu kaydet, Windows'ta önceki güncellemeden kalan eski programı sil
pub fn init() {
    if let Some(exe) = EXE.as_ref() { let _ = std::fs::remove_file(old_path(exe)); }
}
fn old_path(exe: &Path) -> PathBuf { exe.with_file_name(if cfg!(windows) { "renstek-server.old.exe" } else { "renstek-server.old" }) }

/// GitHub Releases'teki sunucu dosyasının adı (Android/Termux statik Linux programını kullanır)
fn asset() -> Option<&'static str> {
    if cfg!(windows) { Some("renstek-server-windows-x64.exe") }
    else if cfg!(all(target_os = "macos", target_arch = "aarch64")) { Some("renstek-server-macos-arm64") }
    else if cfg!(target_os = "macos") { Some("renstek-server-macos-x64") }
    else if cfg!(target_arch = "x86_64") { Some("renstek-server-linux-x64") }
    else if cfg!(target_arch = "aarch64") { Some("renstek-server-linux-arm64") }
    else if cfg!(target_arch = "arm") { Some("renstek-server-linux-armv7") }
    else { None }
}

/// Numaralar 0.1.0'dan yeniden başladığı için 0.x.y, eski 1.x.y'den yenidir
pub fn newer(a: &str, b: &str) -> bool {
    let p = |v: &str| {
        let v = v.trim_start_matches('v').split('.').map(|x| x.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
        let n = |i: usize| v.get(i).copied().unwrap_or(0);
        (n(0) == 0 && n(1) > 0, n(0), n(1), n(2))
    };
    p(a) > p(b)
}

/* ---------- web uygulamalarının diskteki sürümü (index.html içindeki const VERSION) ---------- */
static VCACHE: LazyLock<Mutex<HashMap<PathBuf, (std::time::SystemTime, Option<String>)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
fn local_version(dir: &Path) -> Option<String> {
    let f = dir.join("index.html");
    let mt = std::fs::metadata(&f).and_then(|m| m.modified()).ok()?;
    if let Some((t, v)) = VCACHE.lock().unwrap().get(&f) { if *t == mt { return v.clone(); } }
    let text = std::fs::read_to_string(&f).ok()?;
    let v = text.find("const VERSION = '").and_then(|i| { let r = &text[i + 17..]; r.find('\'').map(|j| r[..j].to_string()) })
        .filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || c == '.'));
    VCACHE.lock().unwrap().insert(f, (mt, v.clone()));
    v
}
/// /api/version — açık sayfalar sunucudaki sürümle kendi sürümünü karşılaştırıp "Yenile" önerir
/// {"server":"1.0.9","apps":{"pms":"1.0.9","pmsm":"1.0.1",…}}
pub fn version_json(st: &AppState) -> Value {
    let apps: serde_json::Map<String, Value> = APPS.iter().filter_map(|(id, _)| {
        let v = local_version(&st.cfg.apps_dir.join(id))?;
        Some((id.trim_start_matches("renstek-").to_string(), Value::String(v)))
    }).collect();
    json!({ "server": VERSION, "apps": apps })
}

/* ---------- curl / tar / git ---------- */
pub(crate) fn cmd(p: &str) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(p);
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }   // konsol penceresi açılmasın
    c
}
fn run(c: &mut Command, what: &str) -> Result<String, String> {
    let o = c.output().map_err(|e| format!("{what} çalıştırılamadı: {e}"))?;
    if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).to_string()) }
    else { let e = String::from_utf8_lossy(&o.stderr).trim().to_string(); Err(if e.is_empty() { format!("{what} başarısız") } else { e }) }
}
fn curl_args(c: &mut Command) -> &mut Command { c.args(["-fsSL", "--retry", "2", "--connect-timeout", "20", "-A", "renstek-server"]) }
fn get_text(url: &str) -> Result<String, String> { run(curl_args(&mut cmd("curl")).arg(url), "curl") }
fn get_file(url: &str, out: &Path) -> Result<(), String> {
    let part = out.with_extension("part");
    run(curl_args(&mut cmd("curl")).arg("-o").arg(&part).arg(url), "curl")?;
    std::fs::rename(&part, out).map_err(|e| e.to_string())
}
struct Rel { tag: String, assets: Vec<(String, String)> }
fn latest(repo: &str) -> Result<Rel, String> {
    let t = get_text(&format!("https://api.github.com/repos/{OWNER}/{repo}/releases/latest"))?;
    let v: Value = serde_json::from_str(&t).map_err(|_| "GitHub yanıtı okunamadı".to_string())?;
    let tag = s(&v, "tag_name").trim_start_matches('v').to_string();
    if tag.is_empty() { return Err("sürüm bulunamadı".into()); }
    Ok(Rel { tag, assets: arr(&v, "assets").iter().map(|a| (s(a, "name"), s(a, "browser_download_url"))).collect() })
}
fn has_git() -> bool { cmd("git").arg("--version").output().map(|o| o.status.success()).unwrap_or(false) }

/// Sunucudaki paket adı: renstek-<uygulama>-<sürüm>-setup.exe, -macos.dmg, -linux.deb, -linux.AppImage, .apk
/// Announce'un paketleri Tauri'nin kendi adlarıyla yayımlanır (Renstek.Announce_0.1.0_x64-setup.exe); burada düzeltilir.
fn package_name(short: &str, ver: &str, n: &str) -> Option<String> {
    if ![".apk", ".exe", ".msi", ".dmg", ".AppImage", ".deb"].iter().any(|x| n.ends_with(x)) { return None; }
    let stem = format!("renstek-{short}-{ver}");
    if n.starts_with(&stem) && !n.starts_with(&format!("{stem}_")) { return Some(n.to_string()); }
    let suffix = [("-setup.exe", "-setup.exe"), (".dmg", "-macos.dmg"), (".AppImage", "-linux.AppImage"), (".deb", "-linux.deb"), (".apk", ".apk")]
        .iter().find(|(e, _)| n.ends_with(e))?.1;
    Some(format!("{stem}{suffix}"))
}

/* ---------- denetim ---------- */
fn check(st: &AppState) -> Value {
    let server = match latest("renstek-server") { Ok(r) => r.tag, Err(e) => return json!({ "error": format!("GitHub'a ulaşılamadı: {e}"), "time": now_ms() }) };
    let apps: Vec<Value> = APPS.iter().map(|(id, name)| {
        let cur = local_version(&st.cfg.apps_dir.join(id));
        let lat = latest(id).ok().map(|r| r.tag);
        let up = matches!((&cur, &lat), (Some(c), Some(l)) if newer(l, c)) || (cur.is_none() && lat.is_some());
        json!({ "id": id, "name": name, "current": cur, "latest": lat, "update": up })
    }).collect();
    let any = newer(&server, VERSION) || apps.iter().any(|a| a["update"] == true);
    json!({ "server": { "current": VERSION, "latest": server, "update": newer(&server, VERSION) }, "apps": apps, "update": any, "time": now_ms() })
}
/// GET /api/update — durum; force ile GitHub yeniden denetlenir (aksi halde 6 saatlik sonuç)
pub fn status(st: &AppState, force: bool) -> Value {
    let stale = { let u = U.lock().unwrap(); !u.running && (force || now_ms() - u.checked > CHECK_EVERY_MS) };
    if stale {
        let c = check(st);
        let mut u = U.lock().unwrap(); u.check = Some(c); u.checked = now_ms();
    }
    let u = U.lock().unwrap();
    json!({ "current": VERSION, "running": u.running, "log": u.log, "check": u.check,
            "result": u.result.as_ref().map(|(ok, m)| json!({ "ok": ok, "msg": m })), "auto": asset().is_some() })
}
/// Arka planda 6 saatte bir denetle (ana sayfada "Yeni sürüm var" görünsün diye)
pub fn spawn_checker(st: S) {
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(90)).await;
        loop {
            let s2 = st.clone();
            let _ = tokio::task::spawn_blocking(move || status(&s2, false)).await;
            tokio::time::sleep(Duration::from_secs(3600)).await;
        }
    });
}

/* ---------- güncelleme ---------- */
fn say(m: impl Into<String>) { let m = m.into(); println!("güncelleme: {m}"); U.lock().unwrap().log.push(m); }

/// POST /api/update — güncellemeyi başlatır; false: zaten sürüyor
pub fn start(st: S) -> bool {
    {
        let mut u = U.lock().unwrap();
        if u.running { return false; }
        u.running = true; u.log.clear(); u.result = None;
    }
    std::thread::spawn(move || {
        let r = update_all(&st);
        let restart = matches!(r, Ok(true));
        {
            let mut u = U.lock().unwrap();
            u.result = Some(match &r {
                Ok(true) => (true, "Sunucu yeni sürümle yeniden başlatılıyor…".into()),
                Ok(false) => (true, "Güncelleme tamamlandı.".into()),
                Err(e) => (false, e.clone()),
            });
            u.checked = 0;
            u.running = restart;   // yeniden başlarken ikinci kez basılmasın
        }
        if restart { std::thread::sleep(Duration::from_millis(1500)); backup(&st, true); restart_self(); }
    });
    true
}

fn update_all(st: &AppState) -> Result<bool, String> {
    let tmp = st.cfg.data_dir.join(".guncelleme");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| format!("Geçici klasör oluşturulamadı: {e}"))?;
    let r = update_inner(st, &tmp);
    let _ = std::fs::remove_dir_all(&tmp);
    r
}
fn update_inner(st: &AppState, tmp: &Path) -> Result<bool, String> {
    // 1) web uygulamaları (PMS, PMSM, POS, POSM) ve sunucu klasöründeki betikler
    let git = has_git();
    let mut errors = 0;
    for r in REPOS {
        let dir = st.cfg.apps_dir.join(r);
        let before = local_version(&dir);
        let res = if git && dir.join(".git").exists() {
            run(cmd("git").arg("-C").arg(&dir).args(["pull", "--ff-only", "-q"]), "git").map(|_| ())
        } else {
            let f = tmp.join(format!("{r}.tar.gz"));
            get_file(&format!("https://codeload.github.com/{OWNER}/{r}/tar.gz/refs/heads/main"), &f)
                .and_then(|_| std::fs::create_dir_all(&dir).map_err(|e| e.to_string()))
                .and_then(|_| run(cmd("tar").arg("-xzf").arg(&f).arg("--strip-components=1").arg("-C").arg(&dir), "tar").map(|_| ()))
        };
        match res {
            Ok(()) => {
                let after = local_version(&dir);
                say(match (r, &before, &after) {
                    ("renstek-server", _, _) => "Sunucu betikleri güncellendi".to_string(),
                    (_, None, Some(a)) => format!("{} v{a} indirildi", name(r)),
                    (_, Some(b), Some(a)) if b != a => format!("{} v{b} → v{a}", name(r)),
                    (_, _, Some(a)) => format!("{} v{a} güncel", name(r)),
                    _ => format!("{} güncellendi", name(r)),
                });
            }
            Err(e) => { errors += 1; say(format!("{} güncellenemedi: {}", name(r), first_line(&e))); }
        }
    }

    // 2) cihaz uygulamalarının kurulum dosyaları (APK, EXE, DMG, AppImage, DEB) → <veri>/downloads
    let dl = st.cfg.data_dir.join("downloads");
    std::fs::create_dir_all(&dl).map_err(|e| e.to_string())?;
    for id in APPS.iter().map(|(id, _)| *id).chain(DEVICE_ONLY.iter().map(|(id, _)| *id)) {
        let short = id.trim_start_matches("renstek-");
        let Ok(rel) = latest(id) else { continue };
        let files: Vec<(String, String)> = rel.assets.iter()
            .filter_map(|(n, u)| Some((package_name(short, &rel.tag, n)?, u.clone()))).collect();
        if files.is_empty() { continue; }
        let mut got = 0;
        for (n, url) in &files {
            let f = dl.join(n);
            if f.exists() { continue; }
            match get_file(url, &f) { Ok(()) => got += 1, Err(e) => { errors += 1; say(format!("{n} indirilemedi: {}", first_line(&e))); } }
        }
        let prefix = format!("renstek-{short}-");
        for e in std::fs::read_dir(&dl).map(|r| r.filter_map(|e| e.ok()).collect::<Vec<_>>()).unwrap_or_default() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with(&prefix) && !files.iter().any(|(f, _)| *f == n) { let _ = std::fs::remove_file(e.path()); }
        }
        if got > 0 { say(format!("{} cihaz uygulamaları v{} indirildi ({got} dosya)", name(id), rel.tag)); }
    }

    // 3) sunucu programı
    let Some(a) = asset() else { say("Bu sistem için hazır sunucu programı yok; sunucu elle güncellenmeli"); return done(errors, false) };
    let rel = latest("renstek-server").map_err(|e| format!("Sunucu sürümü alınamadı: {}", first_line(&e)))?;
    if !newer(&rel.tag, VERSION) { say(format!("Sunucu v{VERSION} güncel")); return done(errors, false); }
    let exe = EXE.clone().ok_or("Sunucu programının yeri bulunamadı")?;
    let url = |n: &str| rel.assets.iter().find(|(x, _)| x == n).map(|(_, u)| u.clone());
    let new = exe.with_file_name(if cfg!(windows) { "renstek-server.new.exe" } else { "renstek-server.new" });
    get_file(&url(a).ok_or("Sunucu dosyası bulunamadı")?, &new).map_err(|e| format!("Sunucu indirilemedi: {}", first_line(&e)))?;
    let sums = get_text(&url("SHA256SUMS").ok_or("SHA256SUMS bulunamadı")?)?;
    let want = sums.lines().find_map(|l| { let mut p = l.split_whitespace(); let h = p.next()?; (p.next()?.trim_start_matches('*') == a).then(|| h.to_lowercase()) });
    let have = hex::encode(sha2::Sha256::digest(std::fs::read(&new).map_err(|e| e.to_string())?));
    if want.as_deref() != Some(have.as_str()) { let _ = std::fs::remove_file(&new); return Err("Sunucu programı doğrulanamadı (SHA-256)".into()); }
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?; }
    let v = run(cmd(&new.to_string_lossy()).arg("--version"), "yeni sunucu").map_err(|e| { let _ = std::fs::remove_file(&new); format!("Yeni sunucu programı çalışmadı: {}", first_line(&e)) })?;
    // Windows çalışan programın üzerine yazmaya izin vermez ama adını değiştirmeye izin verir
    let old = old_path(&exe);
    let _ = std::fs::remove_file(&old);
    if cfg!(windows) { std::fs::rename(&exe, &old).map_err(|e| format!("Program değiştirilemedi: {e}"))?; }
    if let Err(e) = std::fs::rename(&new, &exe) {
        if cfg!(windows) { let _ = std::fs::rename(&old, &exe); }
        return Err(format!("Program değiştirilemedi: {e}"));
    }
    say(format!("Sunucu v{VERSION} → v{}", v.trim()));
    if errors > 0 { say(format!("{errors} dosya alınamadı; sunucu yeniden başladıktan sonra tekrar deneyin")); }
    Ok(true)
}
fn done(errors: usize, restart: bool) -> Result<bool, String> {
    if errors > 0 { Err(format!("Güncelleme tamamlandı, {errors} hata var (ayrıntılar yukarıda)")) } else { Ok(restart) }
}
fn name(id: &str) -> String { APPS.iter().chain(DEVICE_ONLY.iter()).find(|(i, _)| *i == id).map(|(_, n)| n.to_string()).unwrap_or_else(|| "Renstek Server".into()) }
fn first_line(e: &str) -> &str { e.lines().next().unwrap_or(e) }

/// Yeni programla yeniden başla. Unix (Linux, macOS, Termux): aynı süreç numarasıyla yeni programa geçer;
/// systemd, launchd ve başlatma betiği bunu fark etmez. Windows: program kapanır, renstek-start.cmd 3 sn sonra yenisini açar.
fn restart_self() -> ! {
    #[cfg(unix)]
    if let Some(exe) = EXE.as_ref() {
        use std::os::unix::process::CommandExt;
        let e = Command::new(exe).args(std::env::args_os().skip(1)).exec();
        eprintln!("Yeniden başlatılamadı: {e}");
    }
    std::process::exit(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions() {
        assert!(newer("2.10.0", "2.9.9") && newer("v1.4.1", "1.4.0") && !newer("1.4.0", "1.4.0") && !newer("1.3.9", "1.4.0"));
        assert!(newer("v0.12.1", "1.1.3") && !newer("1.1.3", "0.12.1") && newer("0.13.0", "0.12.9") && newer("0.1.10", "0.1.9") && !newer("", "1.1.3"));
        assert!(asset().is_some());
    }
    #[test]
    fn package_names() {
        let p = |n: &str| package_name("announce", "0.1.0", n);
        assert_eq!(p("Renstek.Announce_0.1.0_x64-setup.exe").unwrap(), "renstek-announce-0.1.0-setup.exe");
        assert_eq!(p("Renstek.Announce_0.1.0_amd64.deb").unwrap(), "renstek-announce-0.1.0-linux.deb");
        assert_eq!(p("renstek-announce-0.1.0_android-arm64.apk").unwrap(), "renstek-announce-0.1.0.apk");
        assert!(p("Renstek.Announce_0.1.0_x64_tr-TR.msi").is_none() && p("Renstek.Announce_universal.app.tar.gz").is_none());
        assert_eq!(package_name("pos", "0.13.2", "renstek-pos-0.13.2-setup.exe").unwrap(), "renstek-pos-0.13.2-setup.exe");
    }
}
