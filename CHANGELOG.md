# Değişiklik Günlüğü

## [1.0.0] – 2026-12-14

İlk sürüm.

### Eklenenler
- Renstek PMS, POS ve POSM uygulamalarını yerel ağa sunan sunucu
- SQLite ile veri saklama, sürüm kontrollü kayıt
- Server-Sent Events ile cihazlar arası anlık güncelleme
- Uygulamalara gömülü eşitleme katmanı: çevrimdışı bekletme, çakışmalarda birleştirme
- Günlük otomatik yedek (son 14 gün), JSON yedek indirme ve geri yükleme aracı
- **Her mini sunucuya kurulum:** Linux kurulum betiği Ubuntu, Debian, Raspberry Pi OS, Fedora, Rocky / Alma / RHEL, openSUSE ve Arch'ta; x64 (mini PC) ve ARM (Raspberry Pi) işlemcilerde çalışır
- **Windows kurulumu** (`install.ps1`): Windows 10 / 11 / Server; açılışta oturum açmadan başlayan görev, güvenlik duvarında yerel ağ izni, uyku modunu kapatma
- Node.js yoksa nodejs.org'dan resmi sürüm indirilir ve SHA-256 ile doğrulanır; sistemdeki Node.js'e dokunulmaz
- Açılışta otomatik başlama (systemd; yoksa başlatma betiği ve cron), güvenlik duvarı açıksa (ufw / firewalld) portun açılması
- Ana sayfa: uygulamalar, bağlanma adresleri, bağlı cihaz sayısı, sunucu bilgisi, veriler ve yedek indirme
- Güncelleme betiği
