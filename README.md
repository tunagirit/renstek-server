<p align="center">
  <img src="docs/afis.png" alt="Renstek Server">
</p>

<p align="center">
  <a href="https://github.com/tunagirit/renstek-server/releases/latest"><img src="https://img.shields.io/badge/⬇_Download-F26B1F?style=for-the-badge" alt="⬇ Download"></a>
  &nbsp;
  <a href="docs/KILAVUZ.md"><img src="https://img.shields.io/badge/📖_Guide_(Turkish)-111827?style=for-the-badge" alt="📖 Guide (Turkish)"></a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/Axum-5C4033?style=for-the-badge" alt="Axum">
  <img src="https://img.shields.io/badge/SQLite-003B57?style=for-the-badge&logo=sqlite&logoColor=white" alt="SQLite">
  <img src="https://img.shields.io/badge/JavaScript-F7DF1E?style=for-the-badge&logo=javascript&logoColor=black" alt="JavaScript">
  <img src="https://img.shields.io/badge/HTML5-E34F26?style=for-the-badge&logo=html5&logoColor=white" alt="HTML5">
</p>

<p align="center">
  <a href="https://github.com/tunagirit/renstek-server/releases/latest"><img src="https://img.shields.io/github/v/release/tunagirit/renstek-server?label=version&color=F26B1F" alt="Latest version"></a>
  <img src="https://img.shields.io/badge/Windows_%7C_macOS_%7C_Linux_%7C_Raspberry_Pi_%7C_Android-455a64" alt="Windows | macOS | Linux | Raspberry Pi | Android">
  <img src="https://img.shields.io/badge/license-All%20rights%20reserved-b71c1c" alt="All rights reserved">
</p>

<p align="center"><a href="#english">English</a> · <a href="#türkçe">Türkçe</a></p>

<p align="center">
  <img src="docs/anasayfa.png" width="32%" alt="Home page">
  <img src="docs/kurulum.png" width="60%" alt="Floor designer">
</p>

---

<a id="english"></a>

## 🇬🇧 English

### What is it?
**Renstek Server** is the small server that sits inside the business. The till, the waiters' phones and the front desk all see the same data at the same moment, on the business's own network. If the internet goes down, work goes on.

It connects [Renstek PMS](https://github.com/tunagirit/renstek-pms), [PMSM](https://github.com/tunagirit/renstek-pmsm), [POS](https://github.com/tunagirit/renstek-pos), [POSM](https://github.com/tunagirit/renstek-posm) and [Menu](https://github.com/tunagirit/renstek-menu).

### ✨ Highlights
| | |
|---|---|
| ⚡ **Instant sync** | An order entered on a phone appears at the till right away. A device that loses its connection keeps working and sends its changes later. |
| 🪶 **One small program** | A single file with nothing else to install. A mini PC or a Raspberry Pi is enough. |
| 🏗️ **Visual setup** | Draw your floors, rooms, tables and staff in the browser; every app picks it up within seconds. |
| 🧾 **Activity log** | Who did what, when and where, with filters and Excel export. |
| 🖨️ **Printers and card terminals** | Receipt and kitchen printers, bank terminals and Ingenico fiscal devices. |
| 💾 **Daily backups** | Automatic, with the last 14 days kept. |
| 🔄 **One-click updates** | The server, the apps and the device installers together, checked with SHA-256. |

### 📲 Install
**Windows** (PowerShell, *Run as administrator*):

```powershell
irm https://raw.githubusercontent.com/tunagirit/renstek-server/main/install.ps1 | iex
```

**Linux, macOS, Raspberry Pi:**

```bash
curl -fsSL https://raw.githubusercontent.com/tunagirit/renstek-server/main/install.sh | bash
```

Then open the address it prints on any device on the same network. Every step, printers, backups and troubleshooting are in the **[guide (Turkish)](docs/KILAVUZ.md)**.

> **Trusted local network only.** Don't open the server to the internet, and keep guest Wi-Fi separate.

### 🔑 Demo and licence
The server starts as a **30-day demo** with up to 10 rooms, 5 tables and 2 devices at a time. Contact Renstek for the full version.

---

<a id="türkçe"></a>

## 🇹🇷 Türkçe

### Nedir?
**Renstek Server**, işletmenin içinde duran küçük sunucudur. Kasa, garson telefonları ve resepsiyon aynı veriyi aynı anda, işletmenin kendi ağında görür. İnternet kesilse de iş devam eder.

[Renstek PMS](https://github.com/tunagirit/renstek-pms), [PMSM](https://github.com/tunagirit/renstek-pmsm), [POS](https://github.com/tunagirit/renstek-pos), [POSM](https://github.com/tunagirit/renstek-posm) ve [Menu](https://github.com/tunagirit/renstek-menu)'yü birbirine bağlar.

### ✨ Öne çıkanlar
| | |
|---|---|
| ⚡ **Anında eşitleme** | Telefondan girilen sipariş kasada hemen görünür. Bağlantısı kopan cihaz çalışmayı sürdürür, değişiklikleri sonra gönderir. |
| 🪶 **Tek küçük program** | Tek dosya, başka bir şey kurmak gerekmez. Mini PC ya da Raspberry Pi yeterlidir. |
| 🏗️ **Görsel kurulum** | Katları, odaları, masaları ve personeli tarayıcıda çizin; uygulamalar saniyeler içinde alır. |
| 🧾 **İşlem kayıtları** | Kim, ne zaman, nerede ne yaptı; filtreli ve Excel'e aktarılabilir. |
| 🖨️ **Yazıcı ve kart cihazı** | Fiş ve mutfak yazıcıları, banka POS'ları ve Ingenico yazarkasalar. |
| 💾 **Günlük yedek** | Kendiliğinden alınır, son 14 gün saklanır. |
| 🔄 **Tek düğmeyle güncelleme** | Sunucu, uygulamalar ve cihaz kurulumları birlikte, SHA-256 denetimiyle. |

### 📲 Kurulum
**Windows** (PowerShell, *Yönetici olarak çalıştır*):

```powershell
irm https://raw.githubusercontent.com/tunagirit/renstek-server/main/install.ps1 | iex
```

**Linux, macOS, Raspberry Pi:**

```bash
curl -fsSL https://raw.githubusercontent.com/tunagirit/renstek-server/main/install.sh | bash
```

Kurulumun yazdığı adresi aynı ağdaki herhangi bir cihazda açın. Bütün adımlar, yazıcı ayarı, yedekten dönme ve sorun giderme **[kullanım kılavuzunda](docs/KILAVUZ.md)**.

> **Yalnızca güvenilir yerel ağ içindir.** Sunucuyu internete açmayın, misafir Wi-Fi'ını ayrı tutun.

### 🔑 Demo ve lisans
Sunucu **30 günlük demo** olarak açılır: en fazla 10 oda, 5 masa ve aynı anda 2 cihaz. Tam sürüm için Renstek ile iletişime geçin.

---

<p align="center">
  © 2026 Renstek · <b>All rights reserved / Tüm hakları saklıdır.</b><br/>
  The source is public for viewing only — see <a href="LICENSE">LICENSE</a>. · Kaynak kodu yalnızca incelenmek için açıktır — <a href="LICENSE">LICENSE</a>.
</p>
