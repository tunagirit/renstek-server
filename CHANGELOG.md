# Değişiklik Günlüğü

## [0.13.0] – 2026-12-26

### Eklenenler
- **Renstek Menu (QR menü):** misafir masadaki kodu okutur, menü telefonunda açılır. Ürünler ve fiyatlar POS'tan gelir. Kodlar `/renstek-menu/qr.html` sayfasından yazdırılır
- **Misafir kapısı (port 3001):** yalnızca menüyü verir; işletme verileri ve diğer uygulamalar bu porttan açılmaz. Misafir Wi-Fi'ından 3000 portunu kapatıp yalnızca 3001'e izin verin. `MENU_PORT` ile değişir, 0 kapatır. Var olan kurulumda güvenlik duvarına 3001 için izin eklemek üzere kurulum komutunu bir kez daha çalıştırın
- **Renstek Launcher:** ana sayfadaki "Cihaz uygulamaları" bölümünden indirilir; PMS, POS ve Announce'u kurar ve günceller
- `GET /api/menu`: ürün, fiyat, kategori ve masa adları

## [0.12.2] – 2026-12-26

### Değişenler
- **Yeni sürüm numarası:** uygulama artık yeni sıradaki numarasını gösteriyor. Yeni özellik yok

## [0.12.1] – 2026-12-26

### Değişenler
- **Yeni sürüm numaralarına hazırlık:** sürümler bundan sonra 0.1.0'dan başlayan sırayla numaralanacak. Sunucu ve cihaz uygulamaları bu sürümle yeni numaraları da güncelleme olarak tanır; bu yüzden bu sürümü atlamadan kurun

## [0.12.0] – 2026-12-15

### Eklenenler
- **Ingenico yazarkasa POS bağlantısı (GMP3):** Move/5000F, iWE280, IDE280 gibi Ingenico yazarkasa POS cihazları sunucuya ağdan (ya da USB / seri port) bağlanır
  - Kurulum → Yazıcı ve POS: ödeme cihazı türü **Ingenico yazarkasa POS**; cihazın IP adresi ve portu (7500), **Bağlantıyı dene** ve **Eşleştir** düğmeleri, cihazdaki departman ve KDV oranları
  - Cihazla konuşan **GMPSmartDLL.dll** dosyası Ingenico / Worldline'ındır ve programla gelmez: işletme kendi dosyasını kurulum sayfasından bir kez yükler (32 ve 64 bit desteklenir)
  - Kasadan ya da garson telefonundan gönderilen adisyon mali fişe yazılır (ürünler, indirim, servis ücreti; KDV oranına göre departman), tutar cihaza kendiliğinden gider, ödeme onaylanınca mali fiş cihazdan çıkar
  - Güvenlik: bir ödeme isteği cihaza yalnızca bir kez gider, kendiliğinden tekrarlanmaz. Cihaz cevap vermezse sonuç "bilinmiyor" olarak bildirilir ve kasiyer cihaz ekranına bakarak işaretler. Önceki satıştan kalan ödemesiz açık fiş iptal edilir
  - Yalnızca Windows'ta çalışan sunucuda kullanılabilir
- `GET /api/gmp/status`, `POST /api/gmp/dll`, `POST /api/gmp/test`, `POST /api/gmp/pair`, `POST /api/gmp/sale`, `GET /api/gmp/result/<id>`

## [0.11.0] – 2026-12-15

### Eklenenler
- **Fiş yazıcıları ve ödeme (kart) cihazları:** kurulum sayfasına **Yazıcı ve POS** adımı eklendi
  - Kasadaki küçük fiş yazıcıları (80 / 58 mm, ESC/POS): ağ yazıcısı (IP adresi, port 9100) ya da sunucu bilgisayarına USB ile takılı yazıcı
  - Her yazıcıya görev verilir: hesap fişi, mutfak fişi; birden çok satış noktası varsa hangisine ait olduğu
  - **Deneme fişi** düğmesiyle yazıcı kurulumda denenir
  - Ödeme cihazları: klasik (tuşlu) banka POS'u ya da üzerine Renstek POSM kurulan Android POS
- `POST /api/print`: uygulamalardan gelen fişi Türkçe karakterlerle (PC857) yazıcıya basar, kağıdı keser
- `GET /api/printers`: sunucu bilgisayarında kurulu yazıcıların listesi (Windows, macOS, Linux)

## [0.10.0] – 2026-12-15

### Eklenenler
- **Demo sürüm ve lisans:** GitHub'dan kurulan sunucu demo olarak çalışır. Satın alan işletmeye, sunucunun kimliğine bağlı bir lisans kodu verilir; kod ana sayfadaki **Lisans** kartından girilir ve tam sürüme geçilir
  - 30 günlük deneme; süre dolunca veriler silinmez, görüntülenebilir, yeni kayıt girilemez
  - En fazla 10 oda, 5 masa, 3 garson / 3 otel personeli ve aynı anda 2 cihaz (kurulum sayfası ve sunucu denetler)
  - Yedek indirme ve işlem kayıtlarının Excel'e aktarımı kapalı (sunucu kendi içinde saatlik yedek almaya devam eder)
- `/api/license`: lisans durumu, sunucu kimliği ve sınırlar; `POST /api/license`: lisans kodu (yönetici şifresi gerekir); `POST /api/license/ping`: cihaz sınırı
- Eşitleme katmanı: demo süresi dolunca sunucunun reddettiği değişiklik cihazda geri alınır

## [0.9.0] – 2026-12-15

> Sürüm numaraları baştan sıralı hale getirildi (1.0.0 → 1.0.9 → 1.1.0 …). Bu sürüm önce v2.4.0 olarak yayımlanmıştı.

### Eklenenler
- **Uygulamanın içinden güncelleme:** ana sayfadaki **Güncelleme** kartından tek düğmeyle sunucu programı, PMS · PMSM · POS · POSM ve cihaz uygulamalarının kurulum dosyaları GitHub'daki son sürüme getirilir. Windows, Linux, macOS ve Android/Termux'ta çalışır; sunucu programı SHA-256 ile doğrulanır, kendini değiştirip yeniden başlar. Veriler korunur
- Sunucu 6 saatte bir yeni sürüm olup olmadığını denetler ve ana sayfada gösterir
- `/api/version`: açık ekranlar sunucu güncellenince "Yeni sürüm yüklendi · Yenile" bildirimi gösterir (iPhone/iPad dahil)
- `/api/update`: güncelleme durumu ve başlatma (yönetici şifresi gerekir)

### Değişenler
- Yeniden başlarken adres meşgulse sunucu 10 saniyeye kadar bekler

## [0.8.0] – 2026-12-15

### Eklenenler
- **Renstek PMSM:** otel personeli uygulaması sunucudan `/renstek-pmsm/` adresinde açılır; kurulum ve güncelleme betikleri onu da indirir, Android uygulaması ana sayfadaki **Cihaz uygulamaları**'na gelir
- **Kurulum → Otel personeli:** oda görevlisi, kat şefi, teknik servis, resepsiyon ve müdürler ad, görev ve 4 haneli PIN ile eklenir; PMSM'ye kendi PIN'leriyle girerler, PMS'teki personel listesi buradan gelir

## [0.7.0] – 2026-12-15

### Eklenenler
- **macOS'a kurulum:** aynı kurulum komutu Mac'te de çalışır; sunucu arka plan servisi (launchd) olarak kurulur. Intel Mac için de hazır program derlenir
- **Android'e kurulum (Termux):** eski bir telefon ya da tablet sunucu olabilir; telefon uyusa da çalışır, Termux:Boot ile açılışta başlar
- Cihaz uygulamaları listesine macOS (.dmg) ve Linux (.AppImage, .deb) kurulumları eklendi; masaüstü uygulamaları bunlarla da kendini günceller

## [0.6.0] – 2026-12-15

### Eklenenler
- `GET /api/apps`: sunucudaki indirilebilir uygulama sürümlerini listeler. Android ve Windows uygulamaları açılışta buna bakar, yeni sürüm varsa "Yeni sürüm bulundu" der ve kendi içinden günceller

## [0.5.0] – 2026-12-15

### Değişenler
- **Sunucu Rust ile yeniden yazıldı:** artık tek bir program dosyasıdır (≈ 4 MB). Node.js kurmak gerekmez; bellek kullanımı yaklaşık 6–10 MB'a indi. API, veritabanı, işlem kayıtları, kurulum sayfası ve yönetici şifresi aynen korunur; v1'den güncellemede veriler olduğu gibi kullanılır
- **Hazır programlar:** her sürümde Linux (x64, arm64 / Raspberry Pi 4–5, armv7 / 32-bit Pi), Windows (x64) ve macOS (Apple Silicon) için program derlenir ve Releases'e eklenir; kurulum ve güncelleme betikleri doğru olanı indirip SHA-256 ile doğrular
- Yönetici şifresini sıfırlama ve yedekten geri yükleme artık programın komutlarıdır: `renstek-server reset-pass`, `renstek-server restore <yedek>`
- `update.sh` Node.js ile kurulmuş sunucuyu kendiliğinden yeni programa geçirir

### Eklenenler
- **Cihaz uygulamaları:** ana sayfada Android (garson telefonu) ve Windows (kasa, resepsiyon) uygulamalarının indirme bağlantıları; kurulum ve güncelleme betikleri bunları sunucuya indirir, cihazlar internete çıkmadan kurar
- İşlem kayıtlarında porsiyon değişiklikleri ("1,5 porsiyon") görünür

## [0.4.1] – 2026-12-15

### Değişenler
- Etkinlik günlüğündeki ödeme kayıtlarında, kişi kişi alınan ödemelerde kişinin adı, eşit bölünen ödemelerde "Eşit pay" yazar

## [0.4.0] – 2026-12-15

### Eklenenler
- **Kurulum modu:** sunucu ilk kurulduğunda ana sayfada **Kurulum modu** kartı çıkar. `http://<sunucu>:3000/kurulum` adresindeki adım adım sihirbazla işletme tasarlanır; kaydedilince sunucuya bağlı tüm PMS, POS ve garson telefonları birkaç saniye içinde bu kuruluma geçer
- **İşletme türü:** otel, restoran / kafe ya da otel + restoran; işletme adı, şehir, yıldız, giriş-çıkış saatleri
- **Katları blok blok çizme:** her kat kare kare bir zemin; oda, koridor, ortak alan, merdiven, asansör ve duvar blokları dokunarak ya da sürükleyerek yerleştirilir. Tek seferde sürüklenen bloklar tek oda olur, var olan odanın üzerinden başlanırsa oda büyür. Odalar otomatik numaralanır; numara, tip ve özellikler (deniz manzarası, balkon, jakuzi…) düzenlenir. **Bu katı kopyala** ile üst katlar hızlıca oluşturulur; geri al / yinele (Ctrl+Z), zemin boyutu, yakınlaştırma
- **Oda tipleri:** ad, kapasite ve gecelik fiyat; kat planında her tip kendi renginde
- **Restoran:** satış noktaları (restoran, bar, kafe), alanlar, masa ön eki, ilk numara, masa ve kişi sayısı; otel için oda servisi
- **Garsonlar:** isim ve 4 haneli PIN (boş olanlara rastgele PIN verilebilir)
- **Gerçek kullanıma geçiş:** ilk kurulumda demo adisyonlar, raporlar, rezervasyonlar ve bakım kayıtları silinir; menü örnekle ya da boş başlar. Sonraki düzenlemelerde veriler korunur, açık adisyonu olan masalar kaldırılmaz
- **Yönetici şifresi:** kurulum şifreyle korunur; art arda 5 yanlış denemede 5 dakika beklenir. Unutulursa `node tools/reset-pass.js` ile sıfırlanır
- İşlem kayıtlarına "İşletme kurulumu kaydedildi" (özetiyle) ve gün içinde eklenen ek masalar düşer

### Değişenler
- Eşitleme katmanı salt okunur anahtarları destekler (`data-ro`): işletme kurulumu cihazlardan değiştirilemez, yalnızca sunucudan okunur
- İşlem kayıtlarında kurulumdan gelen satış noktası adları ve kaldırılmış geçici masaların adı doğru görünür

## [0.3.0] – 2026-12-14

### Eklenenler
- İşlem kayıtlarında ürün çeşitleri ve çıkarılan malzemeler (ör. “Çikolata, Antep fıstığı”, “Soğansız, turşusuz”) görünür; malzeme / çeşit değişiklikleri ayrı kayıt olarak yazılır
- Menüdeki çeşit ve malzeme listesi değişiklikleri kaydedilir

### Düzeltmeler
- Kasada eklenen ürün, aynı üründen daha önce telefondan eklenmiş olsa da kasiyerin adıyla kaydedilir

## [0.2.0] – 2026-12-14

### Eklenenler
- **İşlem kayıtları:** POS, POSM ve PMS'te yapılan her işlem kim, ne zaman, nerede bilgisiyle kaydedilir: masa açma, ürün ekleme / çıkarma (adet, not, tutar), mutfağa gönderme, hesap isteme, masa taşıma, indirim, ödeme ve hesap kapatma, iptal, menü ve fiyat değişiklikleri, gün sonu; PMS'te rezervasyon, giriş / çıkış, tahsilat, iptal ve odaya yazılan harcamalar
- Telefondan yapılan işlemler garsonun, kasadan yapılanlar kasiyerin adıyla kaydedilir
- **Kayıtlar sayfası** (`/kayitlar`): tarih, uygulama ve personel filtreleri, serbest arama, canlı güncelleme, Excel (CSV) indirme
- **Saklama süresi:** 1 hafta, 1 ay, 3 ay, 1 yıl veya süresiz; eski kayıtlar her saat kendiliğinden silinir
- Ana sayfada işlem kayıtları kartı

## [0.1.0] – 2026-12-14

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
