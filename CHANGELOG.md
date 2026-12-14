# Değişiklik Günlüğü

## [1.0.1] – 2026-12-14

### Eklenenler
- **Her mini sunucuya kurulum:** Linux kurulum betiği artık Ubuntu, Debian, Raspberry Pi OS, Fedora, Rocky / Alma / RHEL, openSUSE ve Arch'ta; x64 (mini PC) ve ARM (Raspberry Pi) işlemcilerde çalışır
- **Windows kurulumu** (`install.ps1`): Windows 10 / 11 / Server; Node.js'i indirir, açılışta oturum açmadan başlayan görev kurar, güvenlik duvarında portu yerel ağa açar, uyku modunu kapatır
- Node.js yoksa nodejs.org'dan resmi sürüm indirilir ve SHA-256 ile doğrulanır; sistemdeki Node.js'e dokunulmaz
- systemd olmayan Linux sistemlerinde başlatma betiği ve açılışta çalıştırma (cron)
- Güvenlik duvarı açıksa (ufw / firewalld) port otomatik açılır
- Ana sayfada sunucu bilgisi (cihaz adı, işletim sistemi, Node.js sürümü, veri klasörü)
- Renstek Server logosu ve uygulama simgeleri

### Değişenler
- README baştan yazıldı: cihaz önerileri, Linux / Windows / elle kurulum, yönetim komutları, sorun giderme

 – 2026-12-14

İlk sürüm.

### Eklenenler
- Renstek PMS, POS ve POSM uygulamalarını yerel ağa sunan sunucu
- SQLite ile veri saklama, sürüm kontrollü kayıt
- Server-Sent Events ile cihazlar arası anlık güncelleme
- Uygulamalara gömülü eşitleme katmanı: çevrimdışı bekletme, çakışmalarda birleştirme
- Günlük otomatik yedek (son 14 gün), JSON yedek indirme ve geri yükleme aracı
- Raspberry Pi kurulum betiği ve otomatik başlayan sistem servisi
- Güncelleme betiği
