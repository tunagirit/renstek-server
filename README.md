<p align="center"><img src="https://raw.githubusercontent.com/tunagirit/renstek-pms/main/assets/icon.svg" width="72" alt="Renstek"></p>
<h1 align="center">renstek server</h1>

<p align="center">
  <b>Renstek PMS, POS ve POSM için yerel sunucu.</b><br/>
  Raspberry Pi'ye kurulur; kasa, garson telefonları ve resepsiyon aynı veriyi anında görür.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/version-v1.0.0-455a64?style=for-the-badge" alt="v1.0.0">
  <img src="https://img.shields.io/badge/Raspberry_Pi_5-64--bit-c51a4a?style=for-the-badge" alt="Raspberry Pi 5">
  <img src="https://img.shields.io/badge/Node.js-22.13+-F26B1F?style=for-the-badge" alt="Node.js 22.13+">
</p>

<p align="center"><img src="docs/anasayfa.png" width="520" alt="Renstek Server ana sayfası"></p>

---

## Nedir?
**Renstek Server**, otelin içinde (ya da evde test için) çalışan küçük bir sunucudur.

- **[Renstek PMS](https://github.com/tunagirit/renstek-pms)**, **[Renstek POS](https://github.com/tunagirit/renstek-pos)** ve **[Renstek POSM](https://github.com/tunagirit/renstek-posm)** uygulamalarını aynı ağdaki tüm cihazlara sunar.
- Verileri sunucudaki tek bir SQLite dosyasında saklar.
- Bir cihazdaki değişikliği diğer cihazlara anında iletir: garson telefondan siparişi girer, kasada ve resepsiyonda hemen görünür.
- **İnternet gerekmez.** Cihazların aynı Wi-Fi ağında olması yeterlidir.
- Bağlantı koparsa cihazlar çalışmaya devam eder; değişiklikler cihazda bekler ve bağlantı gelince gönderilir. Aynı anda yapılan değişiklikler birleştirilir.

Uygulamalar GitHub Pages'teki demo adreslerinden açıldığında bugünkü gibi **demo modunda** çalışır; sunucuya hiç bağlanmaz.

## Kurulum (Raspberry Pi)
Raspberry Pi OS **64-bit** kurulu, ağa bağlı bir Pi ve SSH erişimi yeterli.

```bash
curl -fsSL https://raw.githubusercontent.com/tunagirit/renstek-server/main/install.sh | bash
```

Kurulum betiği:
1. Node.js 22'yi kurar (yoksa),
2. sunucuyu ve üç uygulamayı `~/renstek` klasörüne indirir,
3. Pi her açıldığında otomatik başlayan `renstek` servisini kurar,
4. bağlanacağınız adresleri yazar.

Kurulum bitince telefondan ya da bilgisayardan şu adresi açın:

```
http://<pi-adresi>:3000/
```

| Adres | Uygulama |
|---|---|
| `http://<pi-adresi>:3000/renstek-pms/` | Resepsiyon / otel yönetimi |
| `http://<pi-adresi>:3000/renstek-pos/` | Restoran ve bar kasası |
| `http://<pi-adresi>:3000/renstek-posm/` | Garson telefonu (demo PIN: 1234) |

`<pi-adresi>` yerine kurulumun yazdığı IP adresini (ör. `192.168.1.40`) ya da `raspberrypi.local` yazabilirsiniz.

## Uygulama olarak yükleme (telefon / bilgisayar)
Renstek PMS, POS ve POSM yüklenebilir uygulamalardır (PWA). Tarayıcılar yükleme izni için **HTTPS** ister; Pi ise ağda düz `http://` ile çalışır. Ev / otel ağında test için cihaz başına bir kez şu ayarı açın:

1. Chrome'da (Android veya Windows) `chrome://flags/#unsafely-treat-insecure-origin-as-secure` adresine gidin — Edge'de `edge://flags/#unsafely-treat-insecure-origin-as-secure`
2. Kutuya Pi'nin adresini yazın, ör. `http://192.168.1.40:3000`
3. **Enabled** seçip tarayıcıyı yeniden başlatın

Artık adres çubuğunda yükle simgesi ve uygulamalardaki **Yükle** düğmesi görünür. iPhone'da bu ayar gerekmez: Safari → Paylaş → **Ana Ekrana Ekle**.

## Günlük kullanım
| İş | Komut |
|---|---|
| Durum | `systemctl status renstek` |
| Canlı günlük | `journalctl -u renstek -f` |
| Yeniden başlat | `sudo systemctl restart renstek` |
| Güncelle | `bash ~/renstek/renstek-server/update.sh` |

## Yedekleme
- Sunucu her gün otomatik yedek alır: `~/renstek/data/backups/` (son 14 gün).
- Ana sayfadaki **Yedeği indir** bağlantısıyla anlık yedek indirilebilir.
- Geri yükleme:

```bash
sudo systemctl stop renstek
cd ~/renstek/renstek-server && node --disable-warning=ExperimentalWarning tools/restore.js ~/renstek/data/backups/renstek-2026-12-14.json
sudo systemctl start renstek
```

Asıl veri dosyası `~/renstek/data/renstek.db`. SD kart bozulmalarına karşı yedekleri düzenli olarak bir USB belleğe kopyalamanız önerilir.

## Güvenlik
Bu ilk sürüm **yalnızca güvenilir yerel ağ** içindir: henüz kullanıcı girişi yoktur ve ağdaki herkes verilere erişebilir. Sunucuyu internete açmayın (modemde port yönlendirmesi yapmayın). Kullanıcı girişi ve roller sonraki sürümde gelecek.

## Nasıl çalışır?
- **Sunucu:** `server.js`, dış bağımlılığı olmayan bir Node.js sunucusudur. Veriler `node:sqlite` ile saklanır, değişiklikler Server-Sent Events ile yayınlanır.
- **Uygulamalar:** Her uygulamanın içinde `client/renstek-sync.js` gömülüdür. Uygulama sunucudan açıldığında verileri sunucudan alır, değişiklikleri sürüm numarasıyla gönderir; çakışmada sunucudaki son halin üzerine kendi değişikliklerini uygulayıp tekrar dener.
- `client/renstek-sync.js` değiştirildiğinde uygulamalara yeniden gömmek için: `node tools/embed.js <uygulamaların klasörü>`

### API
| Yöntem | Yol | Açıklama |
|---|---|---|
| GET | `/api/health` | Sunucu durumu |
| GET | `/api/docs` | Kayıtların listesi |
| GET | `/api/docs/:anahtar` | Kayıt ve sürümü |
| PUT | `/api/docs/:anahtar` | `{ base, client, data }` — sürüm eşleşmezse 409 |
| GET | `/api/events` | Canlı değişiklik akışı (SSE) |
| GET | `/api/backup` | Tüm verilerin JSON yedeği |

## Yol haritası
- Kullanıcı girişi ve roller (resepsiyon, garson, kasiyer, yönetici)
- Mutfak / bar ekranı
- Birden fazla otel desteği
- Bulut yedekleme

---

<p align="center">
  © 2026 Renstek · <b>All rights reserved / Tüm hakları saklıdır.</b><br/>
  Kaynak kodu yalnızca incelenmek için açıktır — <a href="LICENSE">LICENSE</a>.
</p>
