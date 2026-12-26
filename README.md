<p align="center"><img src="assets/icon.svg" width="80" alt="Renstek Server"></p>
<h1 align="center">renstek server</h1>

<p align="center">
  <b>Renstek PMS, POS ve POSM için işletme içi yerel sunucu.</b><br/>
  Restoranın, kafenin ya da otelin kendi ağında çalışır: kasa, garson telefonları ve resepsiyon aynı veriyi anında görür.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/version-v0.13.0-455a64?style=for-the-badge" alt="v0.13.0">
  <img src="https://img.shields.io/badge/Linux-x64_·_ARM-F26B1F?style=for-the-badge" alt="Linux">
  <img src="https://img.shields.io/badge/Windows-10_·_11_·_Server-F26B1F?style=for-the-badge" alt="Windows">
  <img src="https://img.shields.io/badge/Rust-tek_dosya-455a64?style=for-the-badge" alt="Rust · tek dosya">
</p>

<p align="center"><img src="docs/anasayfa.png" width="520" alt="Renstek Server ana sayfası"></p>

---

## Nedir?
**Renstek Server**, işletmenin içinde duran küçük bir sunucudur.

- **[Renstek PMS](https://github.com/tunagirit/renstek-pms)**, **[Renstek PMSM](https://github.com/tunagirit/renstek-pmsm)**, **[Renstek POS](https://github.com/tunagirit/renstek-pos)** ve **[Renstek POSM](https://github.com/tunagirit/renstek-posm)** uygulamalarını aynı ağdaki tüm cihazlara sunar.
- Verileri sunucudaki tek bir SQLite dosyasında saklar ve her gün otomatik yedek alır.
- **İşlem kayıtları** tutar: hangi garson hangi masaya ne sipariş etti, notu neydi, kim hesabı kapattı, resepsiyonda kim giriş yaptı.
- Bir cihazdaki değişikliği diğerlerine anında iletir: garson siparişi telefondan girer, kasada ve resepsiyonda hemen görünür.
- **İnternet gerekmez.** Cihazların sunucuyla aynı ağda (Wi-Fi veya kablo) olması yeterlidir; internet kesilse de işletme çalışmaya devam eder.
- Bir cihazın bağlantısı koparsa o cihaz çalışmayı sürdürür; değişiklikler cihazda bekler, bağlantı gelince gönderilir. Aynı anda yapılan değişiklikler birleştirilir.

## Hangi cihaza kurulur?
Sürekli açık kalacak herhangi bir küçük bilgisayar yeterli. Sunucu Rust ile yazılmış **tek bir dosyadır** (≈ 4 MB); Node.js ya da başka bir şey kurmak gerekmez ve çok az bellek kullanır (≈ 6–10 MB).

| Cihaz | İşletim sistemi | Kurulum |
|---|---|---|
| **Mini PC** (Intel NUC, Beelink, Lenovo Tiny, HP Mini vb.) | Ubuntu Server / Debian | [Linux](#linux) |
| **Mini PC / kasa bilgisayarı** | Windows 10, 11 | [Windows](#windows) |
| **Raspberry Pi** 4 / 5 | Raspberry Pi OS (64-bit) | [Linux](#linux) |
| **Sunucu** veya sanal makine (Proxmox, VMware, Hyper-V) | Linux veya Windows Server | [Linux](#linux) / [Windows](#windows) |
| **Mac** (Mac mini vb., Apple Silicon veya Intel) | macOS 11+ | [macOS](#macos) |
| **Android telefon / tablet** (eski bir telefon olabilir) | Android 7+, Termux ile | [Android](#android) |
| Diğer (NAS…) | hazır program olmayan sistemler | [Elle kurulum](#elle-kurulum) |

**iPhone / iPad sunucu olamaz:** iOS, ekranı kapanan ya da arka plana geçen uygulamaları birkaç saniye içinde durdurur; sürekli açık bir sunucu çalıştırmaya izin vermez. iPhone ve iPad'ler Renstek'i **kullanmak** için (POSM, PMSM) bağlanır.

**Öneriler:** cihazı modeme **kabloyla** bağlayın, modemden ona **sabit IP** verin (DHCP rezervasyonu) ve mümkünse küçük bir **UPS**'e takın. Raspberry Pi'de SD kart yerine USB SSD kullanmak veri güvenliğini artırır.

---

## Linux
Ubuntu, Debian, Raspberry Pi OS, Fedora, Rocky / Alma / RHEL, openSUSE ve Arch'ta çalışır; Intel/AMD (x64) ve ARM (Raspberry Pi) işlemcileri destekler.

Sunucuda bir terminal açın (ya da SSH ile bağlanın) ve yapıştırın:

```bash
curl -fsSL https://raw.githubusercontent.com/tunagirit/renstek-server/main/install.sh | bash
```

Betik şunları yapar:
1. Eksikse `git` ve `curl` kurar
2. Üç uygulamayı ve sunucu dosyalarını `~/renstek` klasörüne indirir
3. İşlemciye uygun sunucu programını (x64, arm64, armv7) GitHub'dan indirip SHA-256 ile doğrular; Android ve Windows uygulamalarını da sunucunun ana sayfasından indirilebilsin diye alır
4. Açılışta kendiliğinden başlayan `renstek` servisini kurar (systemd; systemd yoksa cron)
5. Güvenlik duvarı açıksa (ufw / firewalld) portu yerel ağa açar
6. Bağlanılacak adresleri ekrana yazar

Farklı port veya klasör için: `PORT=8080 RENSTEK_DIR=/srv/renstek bash install.sh`

## macOS
Terminal'i açıp aynı komutu çalıştırın:

```bash
curl -fsSL https://raw.githubusercontent.com/tunagirit/renstek-server/main/install.sh | bash
```

Sunucu arka plan servisi olarak kurulur (launchd), çökerse yeniden açılır. Mac oturum açıkken çalışır: sürekli açık kalacak bir Mac'te **Sistem Ayarları → Kullanıcılar ve Gruplar → Otomatik oturum açma**'yı ve uykuya geçmeyi kapatın. `git` yoksa macOS komut satırı araçlarını kurmayı önerir (`xcode-select --install`).

## Android
Eski bir Android telefon ya da tablet de sunucu olabilir. Play Store'daki sürüm eski olduğu için **Termux**'u [F-Droid](https://f-droid.org/packages/com.termux/) ya da [GitHub](https://github.com/termux/termux-app/releases) üzerinden kurun, açın ve şunu yazın:

```bash
pkg install -y curl && curl -fsSL https://raw.githubusercontent.com/tunagirit/renstek-server/main/install.sh | bash
```

- Telefon uyusa da sunucu çalışır (Termux uyandırma kilidi).
- Telefon yeniden açılınca sunucunun da açılması için **Termux:Boot** eklentisini kurup bir kez açın.
- **Ayarlar → Pil** bölümünde Termux için pil kısıtlamasını kaldırın; telefonu şarjda ve Wi-Fi'da tutun.
- Durdurmak: `~/renstek/renstek-start.sh stop`

## Windows
Windows 10, 11 ve Windows Server 2019 ve üstünde çalışır (x64 ve ARM).

**Başlat** menüsünde *PowerShell*'e sağ tıklayıp **Yönetici olarak çalıştır**'ı seçin ve yapıştırın:

```powershell
irm https://raw.githubusercontent.com/tunagirit/renstek-server/main/install.ps1 | iex
```

Betik şunları yapar:
1. Sunucu programını (`renstek-server.exe`) indirip SHA-256 ile doğrular
2. Üç uygulamayı `C:\Renstek` klasörüne indirir (Git gerekmez); Android ve Windows uygulamalarını da sunucunun ana sayfasından indirilebilsin diye alır
3. Bilgisayar açılınca, kimse oturum açmasa da başlayan **Renstek Server** görevini kurar (Görev Zamanlayıcı)
4. Windows Güvenlik Duvarı'nda portu yalnızca yerel ağa açar
5. Prize takılıyken uyku modunu kapatır (sunucu gece de çalışsın diye)
6. Bağlanılacak adresleri ekrana yazar

Farklı port veya klasör için komuttan önce: `$env:PORT = '8080'; $env:RENSTEK_DIR = 'D:\Renstek'`

## Elle kurulum
Uygulamaları indirin ve [Releases](https://github.com/tunagirit/renstek-server/releases/latest) sayfasından sisteminize uygun programı (`renstek-server-linux-x64`, `-linux-arm64`, `-linux-armv7`, `-windows-x64.exe`, `-macos-arm64`) `renstek-server` klasörüne koyun:

```bash
mkdir renstek && cd renstek
for r in renstek-server renstek-pms renstek-pmsm renstek-pos renstek-posm; do git clone --depth 1 https://github.com/tunagirit/$r; done
cd renstek-server && ./renstek-server
```

Hazır program olmayan bir sistemde [Rust](https://rustup.rs) kuruluysa kaynaktan derleyin: `cargo build --release` (program `target/release/renstek-server`).

Sunucu `http://localhost:3000/` adresinde açılır. Uygulama klasörleri programın bulunduğu klasörün yanında durmalıdır (veya `APPS_DIR` ile gösterin). Ayarlar ortam değişkenleriyle verilir: `PORT` (3000), `HOST` (0.0.0.0), `APPS_DIR` (programın bir üst klasörü), `DATA_DIR` (programın yanındaki `data`).

---

## Kullanım
Kurulumun yazdığı adresi (ör. `http://192.168.1.40:3000/`) aynı ağdaki herhangi bir cihazda açın:

| Kim | Adres |
|---|---|
| Ana sayfa (durum, bağlı cihazlar, yedek) | `http://<sunucu>:3000/` |
| İşletme kurulumu (yönetici) | `http://<sunucu>:3000/kurulum` |
| Resepsiyon — Renstek PMS | `http://<sunucu>:3000/renstek-pms/` |
| Kasa — Renstek POS | `http://<sunucu>:3000/renstek-pos/` |
| Garson telefonu — Renstek POSM | `http://<sunucu>:3000/renstek-posm/` |
| Otel personeli telefonu — Renstek PMSM | `http://<sunucu>:3000/renstek-pmsm/` |

### Uygulama olarak yükleme
Uygulamalar telefona ve bilgisayara uygulama gibi yüklenebilir (PWA). Tarayıcılar yükleme için **HTTPS** ister; yerel sunucu ise `http://` ile çalışır. Bu yüzden her cihazda bir kez şu ayarı açın:

1. Chrome'da `chrome://flags/#unsafely-treat-insecure-origin-as-secure` adresine gidin (Edge'de `edge://flags/#unsafely-treat-insecure-origin-as-secure`)
2. Kutuya sunucunun adresini yazın, ör. `http://192.168.1.40:3000`
3. **Enabled** seçip tarayıcıyı yeniden başlatın

Artık adres çubuğunda yükle simgesi ve uygulamalardaki **Yükle** düğmesi görünür. iPhone'da bu ayar gerekmez: Safari → Paylaş → **Ana Ekrana Ekle**.

## İşletme kurulumu
Sunucu ilk kurulduğunda **kurulum modunda** açılır: ana sayfada **Kurulum modu** kartı görünür. `http://<sunucu>:3000/kurulum` adresindeki sihirbazla işletmenizi tasarlayın; kaydettiğinizde sunucuya bağlı tüm PMS, POS ve garson telefonları birkaç saniye içinde bu kuruluma geçer.

<p align="center"><img src="docs/kurulum.png" width="760" alt="İşletme kurulumu: katları blok blok çizme"></p>

1. **İşletme:** otel, restoran / kafe ya da otel + restoran; ad, şehir, yıldız, giriş-çıkış saatleri.
2. **Oda tipleri:** ad, kapasite, gecelik fiyat. Her tip kat planında kendi renginde görünür.
3. **Katlar:** her kat kare kare bir zemindir. Oda, koridor, ortak alan, merdiven, asansör ve duvar bloklarını dokunarak ya da sürükleyerek yerleştirin. Tek seferde sürüklediğiniz bloklar tek oda olur; var olan bir odanın üzerinden başlarsanız oda büyür. **Seç / düzenle** ile odanın numarasını, tipini ve özelliklerini değiştirin. Bir katı bitirince **Bu katı kopyala** ile üst katları oluşturun (oda numaraları yeni kata göre verilir).
4. **Restoran:** satış noktaları, alanlar, masa ön eki, ilk numara, masa ve kişi sayısı. Otelde **oda servisi** isteğe bağlıdır.
5. **Garsonlar:** isim ve 4 haneli PIN. Garsonlar telefonda bu PIN'le girer.
6. **Yazıcı ve POS:** kasadaki fiş yazıcıları ve kart ödeme cihazları (ayrıntı aşağıda).
7. **Kaydet:** eksikler listelenir. İlk kurulumda demo veriler silinir ve gerçek kullanıma geçilir; sonraki düzenlemelerde satış ve rezervasyonlar korunur.

- Kurulum **yönetici şifresiyle** korunur (ilk kayıtta belirlenir). Şifreyi unutursanız sunucuda: `~/renstek/renstek-server/renstek-server reset-pass ~/renstek/data` (Windows: `C:\Renstek\renstek-server\renstek-server.exe reset-pass C:\Renstek\data`)
- Gün içinde ek masa gerekirse kurulumu değiştirmeye gerek yok: POS ve garson telefonundaki **Ek masa** ile isim ve kişi sayısı verip anında açılır. Geçici masalar hesap kapanınca kalkar.
- Kurulum yapılmadıkça uygulamalar demo verilerle çalışır.

## Fiş yazıcısı ve kart ödeme cihazı
Kurulumun **Yazıcı ve POS** adımında tanımlanır.

**Fiş yazıcıları** (80 veya 58 mm, ESC/POS komutlu termal yazıcılar):
- **Ağ yazıcısı:** Ethernet ya da Wi‑Fi'lı yazıcı. IP adresi, yazıcı açılırken (ya da besleme tuşuna basılı tutarak açınca) bastığı test kağıdında yazar; port çoğunlukla 9100'dür. Yazıcıya modemden sabit IP verin.
- **USB yazıcı:** Renstek Server'ın çalıştığı bilgisayara takılı, sürücüsü kurulu yazıcı; listeden seçilir.
- Her yazıcıya görev verilir: **Hesap fişi** (ara hesap, ödeme fişi, gün sonu) ve/veya **Mutfak fişi**. **Deneme fişi** düğmesiyle hemen denenir.
- Kasada ve garson telefonunda **Hesabı yazdır** dendiğinde fiş pencere açılmadan bu yazıcıdan çıkar. Yazıcı tanımlı değilse cihazın kendi yazdırma penceresi açılır.
- Mutfak fişleri, **Mutfak fişi bu cihazdan basılsın** açık olan kasadan mutfak yazıcısına gönderilir.

**Ödeme (kart) cihazları:**
- **Klasik POS (tuşlu banka cihazı):** kasada ya da garson telefonunda tutar büyük gösterilir; cihaza girilir, kart okutulur, sonuç **Onaylandı / Reddedildi** ile işaretlenir.
- **Android POS:** cihaza Renstek POSM kurulur ve **Bu cihaz ödeme (POS) cihazı** seçilir. Kasadan ya da garsondan gönderilen tutar cihaz ekranına sesli uyarıyla düşer; ödeme alınınca kasaya kendiliğinden bildirilir. Cihaz markasının ödeme uygulamasına doğrudan bağlantı (tutarın otomatik girilmesi), markaya özel POSM sürümüyle eklenir.
- Kartla ödenen masa kasada yeşil **Ödendi** görünür; kasiyer **Hesabı kapat** ile kapatır.
- Not: banka POS'unun fişi ödeme belgesidir; yasal mali fiş (yazarkasa / ÖKC) bunlardan ayrıdır.

## Ingenico yazarkasa POS (Move/5000F vb.)

Ingenico'nun yazarkasa POS cihazları (Move/5000F, iWE280, IDE280 gibi GMP3 destekli modeller) sunucuya bağlanabilir. Kasada ya da garson telefonunda **Kartla öde → Ingenico cihazı** seçilince adisyondaki ürünler mali fişe yazılır, tutar cihaza kendiliğinden gider; misafir kartını okutunca mali fiş cihazdan çıkar ve masa **Ödendi** olur.

**Gerekenler**
1. Renstek Server **Windows** bir bilgisayarda çalışmalı (Ingenico'nun bağlantı dosyası yalnızca Windows'ta çalışır).
2. **GMPSmartDLL.dll** dosyası. Bu dosya Ingenico / Worldline'ındır, lisans gereği Renstek ile gelmez. Ingenico bayinizden ya da yazarkasayı satan firmadan isteyin. 32 ve 64 bit sürümü de çalışır.
3. Cihazda **GMP3 / harici cihaz (ECR) bağlantısı** açık olmalı ve cihaz aynı ağda olmalı (IP adresi cihazın ağ ayarlarında yazar; port genelde 7500). Bu ayarı servisiniz yapar.

**Kurulum:** Kurulum → Yazıcı ve POS → **Ödeme cihazı ekle** → tür **Ingenico yazarkasa POS** → IP adresi → **GMPSmartDLL.dll yükle** → **Eşleştir** (cihazda onay istenebilir) → **Bağlantıyı dene**. Deneme sonucunda cihazdaki departmanlar ve KDV oranları görünür; POS'taki ürün kategorilerinin KDV oranları cihazdaki departmanlardan biriyle aynı olmalıdır.

**Güvenlik:** bir ödeme isteği cihaza yalnızca bir kez gider ve kendiliğinden tekrarlanmaz. Cihaz cevap vermezse kasada "Ödeme sonucu bilinmiyor" görünür; kasiyer cihaz ekranına bakıp **Ödeme alındı** ya da **Alınmadı** der. Cihazda önceki satıştan kalan ödemesiz açık fiş iptal edilir; ödemesi alınmış açık fiş tamamlanır. İlk kullanımda küçük bir tutarla deneyin.

## İşlem kayıtları
Sunucu, uygulamalarda yapılan her işlemi kim, ne zaman, nerede bilgisiyle kaydeder. Ana sayfadaki **İşlem kayıtları** kartından ya da `http://<sunucu>:3000/kayitlar` adresinden açılır.

<p align="center"><img src="docs/kayitlar.png" width="720" alt="İşlem kayıtları"></p>

| Uygulama | Kaydedilen işlemler |
|---|---|
| **POS · POSM** | Masa / oda servisi açma, ürün ekleme ve çıkarma (adet, çeşit, çıkarılan malzeme, not, tutar), mutfağa gönderme, hesap isteme, masa taşıma ve devralma, kişi sayısı, indirim, kısmi ödeme, hesap kapatma (ödeme türleri, odaya yazılan misafir), iptal, menü ve fiyat değişiklikleri, kasada oturum açma, gün sonu |
| **PMS** | Yeni rezervasyon, giriş, çıkış, iptal, no-show, tahsilat, tarih ve oda değişikliği, bakım, kat hizmetleri; POS'tan odaya yazılan harcamalar |

- **Kim:** telefondan yapılan işlemler garsonun, kasadan yapılanlar kasada oturum açmış personelin adıyla kaydedilir.
- **Filtreler:** tarih (bugün, dün, son 7 / 30 gün, tarih aralığı), uygulama, personel ve serbest arama (ürün, masa, oda, not, misafir).
- **Canlı:** sayfa açıkken yeni işlemler anında listeye düşer.
- **Excel:** filtrelenen kayıtlar **Excel (CSV)** düğmesiyle indirilir.
- **Saklama süresi:** sayfanın altından seçilir. **1 hafta**, **1 ay**, **3 ay**, **1 yıl** (varsayılan) veya **süresiz**. Süreden eski kayıtlar her saat kendiliğinden silinir. Satış ve rezervasyon verileri bundan etkilenmez; yalnızca işlem geçmişi silinir. Gerekirse tüm kayıtlar tek düğmeyle silinebilir.

Kayıtlar `data/renstek.db` içinde tutulur; günlük JSON yedeğine dahil değildir.

## Demo sürüm ve lisans

GitHub'dan kurulan sunucu **demo** olarak çalışır:

| Demo sınırı | |
|---|---|
| Süre | 30 gün; sonra kayıtlar görüntülenir, yeni kayıt girilemez |
| Kapasite | en fazla 10 oda, 5 masa, 3 garson, 3 otel personeli |
| Cihaz | aynı anda en fazla 2 cihaz |
| Belgeler | ekranlarda **DEMO** etiketi, yazdırılan belgelerde "DEMO SÜRÜM — geçerli belge değildir" |
| Yedek | yedek indirme ve dışa aktarma kapalı (sunucu kendi içinde yedek almaya devam eder) |

Tam sürüm için Renstek ile iletişime geçin. Satın aldığınızda, sunucunun ana sayfasındaki **Lisans** kartında yazan **sunucu kimliğine** özel bir lisans kodu verilir. Kodu aynı karttaki **Lisans kodu gir** bölümüne yapıştırınca demo kısıtları hemen kalkar. Kod yalnızca o sunucuda geçerlidir.

## Güncelleme

Sunucunun ana sayfasındaki **Güncelleme** kartında **Şimdi güncelle**'ye basın (yönetici şifresi varsa sorulur). Her sistemde (Windows, Linux, macOS, Android/Termux) aynı şekilde çalışır:

1. PMS, PMSM, POS ve POSM'nin son sürümü indirilir.
2. Cihaz uygulamalarının (Android APK, Windows, macOS, Linux) kurulum dosyaları indirilir.
3. Sunucu programı yeni sürümü indirir, SHA-256 ile doğrular, kendini değiştirip yeniden başlar.

Sunucu 6 saatte bir GitHub'ı denetler ve yeni sürüm varsa kartta gösterir. Güncellemeden sonra:

- **Açık ekranlar** (tarayıcı, ana ekran uygulaması, iPhone/iPad): "Yeni sürüm yüklendi · **Yenile**" bildirimi çıkar.
- **Masaüstü ve Android uygulamaları:** "Yeni sürüm hazır · **Güncelle**" bildirimi çıkar. Uygulama kurulum dosyasını sunucudan alıp kendini günceller:
  - Windows: kurulum sessizce çalışır.
  - macOS: uygulama paketi yerinde değiştirilir.
  - Linux AppImage: dosya değiştirilir.
  - Linux deb: yönetici şifresi penceresi açılır.
  - Android: sistemin kurulum onayı istenir.

Uygulamaların ayarlarında **Güncellemeleri denetle** düğmesi de vardır. Komut satırından güncellemek için aşağıdaki **Güncelle** satırındaki komutlar da çalışmaya devam eder.

## Yönetim

| İş | Linux | Windows (Yönetici PowerShell) |
|---|---|---|
| Güncelle | `bash ~/renstek/renstek-server/update.sh` | Kurulum komutunu tekrar çalıştırın |
| Durum | `systemctl status renstek` | `Get-ScheduledTask 'Renstek Server'` |
| Günlük | `journalctl -u renstek -f` | `Get-Content C:\Renstek\data\renstek.log -Wait` |
| Yeniden başlat | `sudo systemctl restart renstek` | `Stop-ScheduledTask 'Renstek Server'; Get-Process renstek-server \| Stop-Process; Start-ScheduledTask 'Renstek Server'` |
| Durdur | `sudo systemctl stop renstek` | `Stop-ScheduledTask 'Renstek Server'; Get-Process renstek-server \| Stop-Process` |
| Kaldır | `sudo systemctl disable --now renstek && sudo rm /etc/systemd/system/renstek.service` | `Unregister-ScheduledTask 'Renstek Server'; Remove-NetFirewallRule -DisplayName 'Renstek Server'` |

Güncelleme ve kaldırma **verilere dokunmaz**. Veriler: Linux'ta `~/renstek/data`, Windows'ta `C:\Renstek\data`.

## Yedekleme
- Sunucu her gün `data/backups/renstek-YYYY-MM-DD.json` dosyasına otomatik yedek alır, son 14 günü saklar.
- Ana sayfadaki **Yedeği indir** bağlantısıyla istediğiniz an yedek indirebilirsiniz.
- Yedekleri düzenli olarak sunucu dışına (USB bellek, başka bilgisayar) kopyalayın.

Yedekten geri yüklemek için önce sunucuyu durdurun, sonra:

```bash
~/renstek/renstek-server/renstek-server restore ~/renstek/data/backups/renstek-2026-12-14.json ~/renstek/data
```

Windows'ta: `C:\Renstek\renstek-server\renstek-server.exe restore C:\Renstek\data\backups\renstek-2026-12-14.json C:\Renstek\data`. Ardından sunucuyu başlatın; cihazlar geri yüklenen veriyi kendiliğinden alır.

## Güvenlik
Bu sürüm **yalnızca güvenilir yerel ağ** içindir. İşletme kurulumu yönetici şifresiyle korunur; diğer veriler için henüz kullanıcı girişi yoktur ve ağdaki herkes verilere erişebilir.

- Sunucuyu internete açmayın (modemde port yönlendirmesi yapmayın).
- Misafir Wi-Fi'si varsa işletme ağından ayrı tutun; garson telefonları ve kasa işletme ağına bağlansın.

Kullanıcı girişi ve roller sonraki sürümlerde gelecek.

## Sorun giderme
| Belirti | Çözüm |
|---|---|
| Telefon adresi açamıyor | Telefon misafir ağında olabilir; sunucuyla aynı ağa bağlayın. Sunucunun IP'si değişmiş olabilir; sabit IP verin. |
| Windows'ta başka cihazdan açılmıyor | Kurulumu tekrar çalıştırın. Ayrı bir antivirüs kendi güvenlik duvarını kullanıyorsa 3000 portuna izin verin. |
| Uygulamada "Bekleyen değişiklik" uyarısı | Cihaz sunucuya ulaşamıyor; bağlantı gelince değişiklikler kendiliğinden gönderilir. |
| Sunucu çalışmıyor | Linux: `journalctl -u renstek -n 50` · Windows: `C:\Renstek\data\renstek.log` |

## Nasıl çalışır?
- **Sunucu:** Rust ile yazılmıştır (`src/`: axum, SQLite). Kurulum ve kayıt sayfaları programın içine gömülüdür; tek dosya olarak dağıtılır. Veriler SQLite'ta saklanır, değişiklikler Server-Sent Events ile yayınlanır. Node.js ile çalışan v1 sürümünün veritabanı ve yönetici şifresi aynen kullanılır.
- **Uygulamalar:** Her uygulamanın içinde `client/renstek-sync.js` gömülüdür. Uygulama sunucudan açıldığında verileri sunucudan alır, değişiklikleri sürüm numarasıyla gönderir; çakışmada sunucudaki son halin üzerine kendi değişikliklerini uygulayıp tekrar dener. GitHub Pages'teki demo adreslerinden açıldığında sunucuya bağlanmaz, demo modunda çalışır.
- Derleme: `cargo build --release` · Testler: `cargo test`
- `client/renstek-sync.js` değiştirildiğinde uygulamalara yeniden gömmek için (geliştirici aracı, Node.js gerekir): `node tools/embed.js <uygulamaların klasörü>`

### API
| Yöntem | Yol | Açıklama |
|---|---|---|
| GET | `/api/health` | Sunucu durumu |
| GET | `/api/docs` | Kayıtların listesi |
| GET | `/api/docs/:anahtar` | Kayıt ve sürümü |
| PUT | `/api/docs/:anahtar` | `{ base, client, data }` — sürüm eşleşmezse 409 |
| GET | `/api/events` | Canlı değişiklik akışı (SSE) |
| GET | `/api/backup` | Tüm verilerin JSON yedeği |
| GET | `/indir/:dosya` | Cihaz uygulamaları (APK, Windows kurulumu) |
| GET | `/api/apps` | İndirilebilir uygulama sürümleri: Android (.apk), Windows (-setup.exe), macOS (.dmg), Linux (.AppImage, .deb) |
| GET | `/api/version` | Sunucudaki web uygulamalarının sürümleri — açık sayfalar "Yenile" önerir |
| GET | `/api/update` | Güncelleme durumu; `?check=1` GitHub'ı hemen denetler |
| POST | `/api/update` | Sunucuyu, uygulamaları ve kurulum dosyalarını günceller (şifre varsa `X-Renstek-Admin`) |
| GET | `/api/log` | İşlem kayıtları — `from`, `to` (ms), `app`, `who`, `q`, `limit`, `offset` |
| GET | `/api/log/csv` | Aynı filtrelerle CSV (Excel) |
| GET | `/api/log/meta` | Kayıt sayısı, en eski kayıt, saklama süresi, personel listesi |
| GET | `/api/setup` | Kurulum durumu (`done`, `hasPass`) |
| POST | `/api/setup/login` | `{ pass }` — yönetici şifresini doğrular |
| POST | `/api/setup/password` | `{ pass }` — şifre belirler / değiştirir (şifre varsa `X-Renstek-Admin` başlığı gerekir) |
| PUT | `/api/settings` | `{ logRetentionDays: 7 \| 30 \| 90 \| 365 \| 0 }` |
| DELETE | `/api/log` | Tüm işlem kayıtlarını sil |
| POST | `/api/print` | `{ printer, lines, cut, drawer }` — fişi kurulumdaki yazıcıya basar (`cfg` ile kaydedilmemiş yazıcı denenir) |
| GET | `/api/printers` | Sunucu bilgisayarında kurulu yazıcılar |
| GET | `/api/gmp/status` | Ingenico bağlantısı: Windows mu, GMPSmartDLL.dll yüklü mü (bit, boyut) |
| POST | `/api/gmp/dll` | GMPSmartDLL.dll yükler (yönetici) |
| POST | `/api/gmp/test` · `/api/gmp/pair` | `{ tid }` — cihazı dener (departmanlar) · eşleştirir (yönetici) |
| POST | `/api/gmp/sale` | `{ id, tid, lines:[{name, unit, qty, vat, disc}], total, card, cash }` — mali fiş ve kartla ödeme (tutarlar kuruş) |
| GET | `/api/gmp/result/<id>` | Ödeme isteğinin sonucu (`pending`, `ok`, `unknown`, `error`) |

## Yol haritası
- Kullanıcı girişi ve roller (resepsiyon, garson, kasiyer, yönetici)
- Mutfak / bar ekranı
- HTTPS (uygulama yüklemede ek ayar gerekmesin)
- Birden fazla şube desteği, bulut yedekleme

---

<p align="center">
  © 2026 Renstek · <b>All rights reserved / Tüm hakları saklıdır.</b><br/>
  Kaynak kodu yalnızca incelenmek için açıktır — <a href="LICENSE">LICENSE</a>.
</p>
