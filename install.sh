#!/usr/bin/env bash
# =====================================================================
#  Renstek Server kurulumu — Linux, macOS, Android (Termux)
#  Raspberry Pi OS, Ubuntu, Debian, Fedora, Rocky/Alma/RHEL, openSUSE, Arch...; macOS 11+; Android'de Termux
#  İşlemci: x86_64 (Intel/AMD mini PC, Intel Mac), arm64 (Raspberry Pi 4/5, Apple Silicon, telefonlar), armv7 (32-bit Pi)
#
#  Kullanım:   curl -fsSL https://raw.githubusercontent.com/tunagirit/renstek-server/main/install.sh | bash
#  Ayarlar:    PORT=8080 bash install.sh            (varsayılan 3000)
#              RENSTEK_DIR=/srv/renstek bash install.sh   (varsayılan ~/renstek)
#  Tekrar çalıştırmak güvenlidir: güncelleme yapar, verilere dokunmaz.
# =====================================================================
set -euo pipefail

main() {
DIR="${RENSTEK_DIR:-$HOME/renstek}"
PORT="${PORT:-3000}"
REPOS="renstek-server renstek-pms renstek-pmsm renstek-pos renstek-posm renstek-menu"
GH="https://github.com/tunagirit"
RUN_USER="$(id -un)"

say()  { printf '\n\033[1;38;5;208m▸ %s\033[0m\n' "$*"; }
fail() { printf '\n\033[1;31m✗ %s\033[0m\n' "$*" >&2; exit 1; }

OS="$(uname -s)"
TERMUX=""; if [ -n "${TERMUX_VERSION:-}" ] || [ -d /data/data/com.termux/files/usr ]; then TERMUX=1; fi
case "$OS" in Linux|Darwin) ;; *) fail "Bu betik Linux, macOS ve Android (Termux) içindir. Windows için install.ps1'i kullanın." ;; esac
if [ "$(id -u)" -eq 0 ] || [ -n "$TERMUX" ] || [ "$OS" = Darwin ]; then SUDO=""; else
  command -v sudo >/dev/null 2>&1 || fail "sudo bulunamadı. Betiği root olarak ya da sudo yetkili bir kullanıcıyla çalıştırın."
  SUDO="sudo"
fi

# ---------- paketler: git, curl ----------
pkg_install() {
  if   [ -n "$TERMUX" ]; then pkg install -y "$@"
  elif [ "$OS" = Darwin ]; then fail "git bulunamadı. Terminalde 'xcode-select --install' çalıştırıp komut satırı araçlarını kurun, sonra betiği tekrar çalıştırın."
  elif command -v apt-get >/dev/null 2>&1; then $SUDO apt-get update -y -qq && $SUDO DEBIAN_FRONTEND=noninteractive apt-get install -y -qq "$@"
  elif command -v dnf     >/dev/null 2>&1; then $SUDO dnf install -y -q "$@"
  elif command -v yum     >/dev/null 2>&1; then $SUDO yum install -y -q "$@"
  elif command -v zypper  >/dev/null 2>&1; then $SUDO zypper --non-interactive install "$@"
  elif command -v pacman  >/dev/null 2>&1; then $SUDO pacman -Sy --noconfirm --needed "$@"
  elif command -v apk     >/dev/null 2>&1; then $SUDO apk add --no-cache "$@"
  else fail "Paket yöneticisi tanınmadı. Şunları elle kurun: $*"; fi
}
say "Gerekli paketler kontrol ediliyor"
need=""
for c in git curl; do command -v $c >/dev/null 2>&1 || need="$need $c"; done
if [ -n "$need" ]; then if [ -n "$TERMUX" ]; then pkg_install $need; else pkg_install $need ca-certificates; fi; fi
echo "git ve curl hazır"

# ---------- uygulamalar ----------
say "Uygulamalar indiriliyor: $DIR"
mkdir -p "$DIR/data"
for r in $REPOS; do
  if [ -d "$DIR/$r/.git" ]; then git -C "$DIR/$r" pull --ff-only --quiet && echo "güncellendi: $r"
  else git clone --quiet --depth 1 "$GH/$r" "$DIR/$r" && echo "indirildi:   $r"; fi
done

# ---------- sunucu programı (tek dosya, Rust) ve cihaz uygulamaları ----------
say "Sunucu programı indiriliyor"
BIN="$DIR/renstek-server/renstek-server"
if ! bash "$DIR/renstek-server/tools/fetch.sh" "$DIR"; then
  if command -v cargo >/dev/null 2>&1; then
    say "Hazır program alınamadı; kaynaktan derleniyor (birkaç dakika sürebilir)"
    ( cd "$DIR/renstek-server" && cargo build --release --quiet ) && cp -f "$DIR/renstek-server/target/release/renstek-server" "$BIN"
  fi
fi
[ -x "$BIN" ] || fail "Sunucu programı indirilemedi. İnternet bağlantısını kontrol edip betiği tekrar çalıştırın."

# ---------- otomatik başlatma ----------
if [ "$OS" = Darwin ]; then
  say "Arka plan servisi kuruluyor (oturum açılınca otomatik başlar)"
  PL="$HOME/Library/LaunchAgents/com.renstek.server.plist"
  mkdir -p "$(dirname "$PL")"
  cat > "$PL" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>com.renstek.server</string>
  <key>ProgramArguments</key><array><string>$BIN</string></array>
  <key>WorkingDirectory</key><string>$DIR/renstek-server</string>
  <key>EnvironmentVariables</key><dict>
    <key>PORT</key><string>$PORT</string>
    <key>APPS_DIR</key><string>$DIR</string>
    <key>DATA_DIR</key><string>$DIR/data</string>
  </dict>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>StandardOutPath</key><string>$DIR/data/renstek.log</string>
  <key>StandardErrorPath</key><string>$DIR/data/renstek.log</string>
</dict></plist>
PLIST
  launchctl bootout "gui/$(id -u)/com.renstek.server" 2>/dev/null || true
  launchctl bootstrap "gui/$(id -u)" "$PL"
  MODE=launchd
elif [ -z "$TERMUX" ] && [ -d /run/systemd/system ]; then
  say "Sistem servisi kuruluyor (açılışta otomatik başlar)"
  $SUDO tee /etc/systemd/system/renstek.service >/dev/null <<UNIT
[Unit]
Description=Renstek Server
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=$RUN_USER
WorkingDirectory=$DIR/renstek-server
Environment=PORT=$PORT
Environment=APPS_DIR=$DIR
Environment=DATA_DIR=$DIR/data
ExecStart=$BIN
Restart=always
RestartSec=3

[Install]
WantedBy=multi-user.target
UNIT
  $SUDO systemctl daemon-reload
  $SUDO systemctl enable --quiet renstek
  $SUDO systemctl restart renstek
  MODE=systemd
else
  if [ -n "$TERMUX" ]; then say "Android (Termux): başlatma betiği kuruluyor"; else say "systemd yok: başlatma betiği ve açılış görevi (cron @reboot) kuruluyor"; fi
  cat > "$DIR/renstek-start.sh" <<START
#!/bin/sh
# Renstek Server'ı arka planda başlatır (zaten çalışıyorsa yeniden başlatır); kapanırsa 3 sn sonra yeniden açar.
# Durdurmak için:  $DIR/renstek-start.sh stop
P="$DIR/data"
[ -f "\$P/loop.pid" ] && kill "\$(cat "\$P/loop.pid")" 2>/dev/null
[ -f "\$P/server.pid" ] && kill "\$(cat "\$P/server.pid")" 2>/dev/null
rm -f "\$P/loop.pid" "\$P/server.pid"
[ "\$1" = stop ] && { command -v termux-wake-unlock >/dev/null 2>&1 && termux-wake-unlock; echo "Renstek Server durduruldu."; exit 0; }
# Android: telefon uyusa da sunucu çalışmaya devam etsin
command -v termux-wake-lock >/dev/null 2>&1 && termux-wake-lock
cd "$DIR/renstek-server" || exit 1
nohup sh -c 'echo \$\$ > "$DIR/data/loop.pid"; while :; do PORT=$PORT APPS_DIR="$DIR" DATA_DIR="$DIR/data" "$BIN" & echo \$! > "$DIR/data/server.pid"; wait \$!; sleep 3; done' >> "$DIR/data/renstek.log" 2>&1 &
echo "Renstek Server başlatıldı."
START
  chmod +x "$DIR/renstek-start.sh"
  if [ -n "$TERMUX" ]; then
    # Termux:Boot eklentisi kuruluysa telefon açılınca sunucu da açılır
    mkdir -p "$HOME/.termux/boot"
    printf '#!/data/data/com.termux/files/usr/bin/sh\n%s\n' "$DIR/renstek-start.sh" > "$HOME/.termux/boot/renstek"
    chmod +x "$HOME/.termux/boot/renstek"
  else
  ( crontab -l 2>/dev/null | grep -v renstek-start.sh; echo "@reboot $DIR/renstek-start.sh" ) | crontab - 2>/dev/null \
    || echo "Uyarı: cron bulunamadı; açılışta $DIR/renstek-start.sh dosyasını çalıştıracak şekilde ayarlayın."
  fi
  "$DIR/renstek-start.sh"
  MODE=script
fi

# ---------- güvenlik duvarı ----------
if command -v ufw >/dev/null 2>&1 && $SUDO ufw status 2>/dev/null | grep -q "Status: active"; then
  $SUDO ufw allow 3001/tcp comment "Renstek Menu" >/dev/null || true
  $SUDO ufw allow "$PORT/tcp" comment "Renstek Server" >/dev/null && echo "Güvenlik duvarı (ufw): $PORT/tcp açıldı"
elif command -v firewall-cmd >/dev/null 2>&1 && $SUDO firewall-cmd --state >/dev/null 2>&1; then
  $SUDO firewall-cmd --quiet --permanent --add-port="$PORT/tcp" --add-port=3001/tcp && $SUDO firewall-cmd --quiet --reload && echo "Güvenlik duvarı (firewalld): $PORT/tcp açıldı"
fi

# ---------- kontrol ----------
ok=""
for i in $(seq 20); do curl -fsS "http://127.0.0.1:$PORT/api/health" >/dev/null 2>&1 && { ok=1; break; }; sleep 0.5; done
if [ -n "$ok" ]; then
  say "Renstek Server çalışıyor"
  ips="$(hostname -I 2>/dev/null || true)"
  [ -n "$ips" ] || ips="$(ip -4 -o addr show scope global 2>/dev/null | awk '{sub(/\/.*/,"",$4); print $4}' || true)"
  [ -n "$ips" ] || ips="$(ifconfig 2>/dev/null | awk '/inet / && $2 != "127.0.0.1" {sub("addr:","",$2); print $2}' || true)"
  for ip in $ips; do
    case "$ip" in *:*) ;; *) echo "  http://$ip:$PORT/" ;; esac
  done
  echo "  http://$(uname -n).local:$PORT/"
  echo
  echo "Kasa, telefon ve bilgisayarlar bu sunucuyla aynı ağdayken yukarıdaki adreslerden birini açın."
  echo "Öneri: modem arayüzünden bu cihaza sabit IP (DHCP rezervasyonu) verin; adres hiç değişmez."
  echo "Veriler: $DIR/data"
  [ "$MODE" = systemd ] && echo "Günlük:  journalctl -u renstek -f" || echo "Günlük:  tail -f $DIR/data/renstek.log"
  [ "$MODE" = launchd ] && echo "Not: sunucu Mac'te oturum açıkken çalışır; sürekli açık kalacaksa otomatik oturum açmayı ve 'uykuya geçme'yi kapatın."
  [ -n "$TERMUX" ] && echo "Not: telefon açılınca sunucunun da açılması için Termux:Boot uygulamasını kurup bir kez açın; pil ayarlarında Termux için kısıtlamayı kaldırın."
  true
else
  [ "$MODE" = systemd ] && fail "Sunucu yanıt vermiyor. Ayrıntı: journalctl -u renstek -n 50" || fail "Sunucu yanıt vermiyor. Ayrıntı: $DIR/data/renstek.log"
fi
}

main "$@"   # betik tamamen indirildikten sonra çalışır (curl | bash için)
