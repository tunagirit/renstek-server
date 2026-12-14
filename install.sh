#!/usr/bin/env bash
# =====================================================================
#  Renstek Server kurulumu — Linux
#  Raspberry Pi OS, Ubuntu, Debian, Fedora, Rocky/Alma/RHEL, openSUSE, Arch...
#  İşlemci: x86_64 (Intel/AMD mini PC), arm64 (Raspberry Pi 4/5), armv7 (32-bit Pi)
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
REPOS="renstek-server renstek-pms renstek-pos renstek-posm"
GH="https://github.com/tunagirit"
NODE_DIR="/opt/renstek-node"
RUN_USER="$(id -un)"

say()  { printf '\n\033[1;38;5;208m▸ %s\033[0m\n' "$*"; }
fail() { printf '\n\033[1;31m✗ %s\033[0m\n' "$*" >&2; exit 1; }

[ "$(uname -s)" = Linux ] || fail "Bu betik Linux içindir. Windows için install.ps1'i kullanın; diğer sistemler için README'deki 'Elle kurulum' bölümüne bakın."
if [ "$(id -u)" -eq 0 ]; then SUDO=""; else
  command -v sudo >/dev/null 2>&1 || fail "sudo bulunamadı. Betiği root olarak ya da sudo yetkili bir kullanıcıyla çalıştırın."
  SUDO="sudo"
fi

# ---------- paketler: git, curl, tar ----------
pkg_install() {
  if   command -v apt-get >/dev/null 2>&1; then $SUDO apt-get update -y -qq && $SUDO DEBIAN_FRONTEND=noninteractive apt-get install -y -qq "$@"
  elif command -v dnf     >/dev/null 2>&1; then $SUDO dnf install -y -q "$@"
  elif command -v yum     >/dev/null 2>&1; then $SUDO yum install -y -q "$@"
  elif command -v zypper  >/dev/null 2>&1; then $SUDO zypper --non-interactive install "$@"
  elif command -v pacman  >/dev/null 2>&1; then $SUDO pacman -Sy --noconfirm --needed "$@"
  elif command -v apk     >/dev/null 2>&1; then $SUDO apk add --no-cache "$@"
  else fail "Paket yöneticisi tanınmadı. Şunları elle kurun: $*"; fi
}
say "Gerekli paketler kontrol ediliyor"
need=""
for c in git curl tar gzip; do command -v $c >/dev/null 2>&1 || need="$need $c"; done
[ -n "$need" ] && pkg_install $need ca-certificates
echo "git, curl, tar, gzip hazır"

# ---------- Node.js 22.13+ ----------
node_ok() { "$1" -e 'const [a,b]=process.versions.node.split(".").map(Number);process.exit(a>22||(a===22&&b>=13)?0:1)' >/dev/null 2>&1; }
NODE=""
if command -v node >/dev/null 2>&1 && node_ok "$(command -v node)"; then NODE="$(command -v node)"
elif [ -x "$NODE_DIR/bin/node" ] && node_ok "$NODE_DIR/bin/node"; then NODE="$NODE_DIR/bin/node"
else
  case "$(uname -m)" in
    x86_64|amd64)  ARCH=x64 ;;
    aarch64|arm64) ARCH=arm64 ;;
    armv7l|armv8l) ARCH=armv7l ;;
    *) fail "Bu işlemci desteklenmiyor: $(uname -m). Node.js 22.13+ kurup betiği tekrar çalıştırın." ;;
  esac
  if [ -f /etc/alpine-release ]; then pkg_install nodejs; command -v node >/dev/null && node_ok "$(command -v node)" && NODE="$(command -v node)"; fi
  if [ -z "$NODE" ]; then
    say "Node.js 22 indiriliyor (nodejs.org, linux-$ARCH)"
    BASE="https://nodejs.org/dist/latest-v22.x"
    SUMS="$(curl -fsSL "$BASE/SHASUMS256.txt")"
    FILE="$(printf '%s\n' "$SUMS" | awk '{print $2}' | grep -E "^node-v22\.[0-9.]+-linux-$ARCH\.tar\.gz$" | head -1)"
    [ -n "$FILE" ] || fail "Node.js indirme dosyası bulunamadı (linux-$ARCH)."
    TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT
    curl -fsSL "$BASE/$FILE" -o "$TMP/$FILE"
    ( cd "$TMP" && printf '%s\n' "$SUMS" | grep " $FILE\$" | sha256sum -c --quiet - ) || fail "Node.js dosyası doğrulanamadı (SHA-256)."
    $SUDO rm -rf "$NODE_DIR" && $SUDO mkdir -p "$NODE_DIR"
    $SUDO tar -xzf "$TMP/$FILE" -C "$NODE_DIR" --strip-components=1 --no-same-owner
    NODE="$NODE_DIR/bin/node"
  fi
fi
node_ok "$NODE" || fail "Node.js 22.13 veya üstü kurulamadı."
echo "Node.js $("$NODE" -v)  ($NODE)"

# ---------- uygulamalar ----------
say "Uygulamalar indiriliyor: $DIR"
mkdir -p "$DIR/data"
for r in $REPOS; do
  if [ -d "$DIR/$r/.git" ]; then git -C "$DIR/$r" pull --ff-only --quiet && echo "güncellendi: $r"
  else git clone --quiet --depth 1 "$GH/$r" "$DIR/$r" && echo "indirildi:   $r"; fi
done

# ---------- otomatik başlatma ----------
ARGS="--disable-warning=ExperimentalWarning server.js"
if [ -d /run/systemd/system ]; then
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
ExecStart=$NODE $ARGS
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
  say "systemd yok: başlatma betiği ve açılış görevi (cron @reboot) kuruluyor"
  cat > "$DIR/renstek-start.sh" <<START
#!/bin/sh
# Renstek Server'ı arka planda başlatır (zaten çalışıyorsa yeniden başlatır); kapanırsa 3 sn sonra yeniden açar.
# Durdurmak için:  $DIR/renstek-start.sh stop
P="$DIR/data"
[ -f "\$P/loop.pid" ] && kill "\$(cat "\$P/loop.pid")" 2>/dev/null
[ -f "\$P/node.pid" ] && kill "\$(cat "\$P/node.pid")" 2>/dev/null
rm -f "\$P/loop.pid" "\$P/node.pid"
[ "\$1" = stop ] && { echo "Renstek Server durduruldu."; exit 0; }
cd "$DIR/renstek-server" || exit 1
nohup sh -c 'echo \$\$ > "$DIR/data/loop.pid"; while :; do PORT=$PORT APPS_DIR="$DIR" DATA_DIR="$DIR/data" "$NODE" $ARGS & echo \$! > "$DIR/data/node.pid"; wait \$!; sleep 3; done' >> "$DIR/data/renstek.log" 2>&1 &
echo "Renstek Server başlatıldı."
START
  chmod +x "$DIR/renstek-start.sh"
  ( crontab -l 2>/dev/null | grep -v renstek-start.sh; echo "@reboot $DIR/renstek-start.sh" ) | crontab - 2>/dev/null \
    || echo "Uyarı: cron bulunamadı; açılışta $DIR/renstek-start.sh dosyasını çalıştıracak şekilde ayarlayın."
  "$DIR/renstek-start.sh"
  MODE=script
fi

# ---------- güvenlik duvarı ----------
if command -v ufw >/dev/null 2>&1 && $SUDO ufw status 2>/dev/null | grep -q "Status: active"; then
  $SUDO ufw allow "$PORT/tcp" comment "Renstek Server" >/dev/null && echo "Güvenlik duvarı (ufw): $PORT/tcp açıldı"
elif command -v firewall-cmd >/dev/null 2>&1 && $SUDO firewall-cmd --state >/dev/null 2>&1; then
  $SUDO firewall-cmd --quiet --permanent --add-port="$PORT/tcp" && $SUDO firewall-cmd --quiet --reload && echo "Güvenlik duvarı (firewalld): $PORT/tcp açıldı"
fi

# ---------- kontrol ----------
ok=""
for i in $(seq 20); do curl -fsS "http://127.0.0.1:$PORT/api/health" >/dev/null 2>&1 && { ok=1; break; }; sleep 0.5; done
if [ -n "$ok" ]; then
  say "Renstek Server çalışıyor"
  "$NODE" -e 'for (const i of Object.values(require("os").networkInterfaces()).flat()) if (i.family === "IPv4" && !i.internal) console.log("  http://" + i.address + ":" + process.argv[1] + "/")' "$PORT"
  echo "  http://$(uname -n).local:$PORT/"
  echo
  echo "Kasa, telefon ve bilgisayarlar bu sunucuyla aynı ağdayken yukarıdaki adreslerden birini açın."
  echo "Öneri: modem arayüzünden bu cihaza sabit IP (DHCP rezervasyonu) verin; adres hiç değişmez."
  echo "Veriler: $DIR/data"
  [ "$MODE" = systemd ] && echo "Günlük:  journalctl -u renstek -f" || echo "Günlük:  tail -f $DIR/data/renstek.log"
else
  [ "$MODE" = systemd ] && fail "Sunucu yanıt vermiyor. Ayrıntı: journalctl -u renstek -n 50" || fail "Sunucu yanıt vermiyor. Ayrıntı: $DIR/data/renstek.log"
fi
}

main "$@"   # betik tamamen indirildikten sonra çalışır (curl | bash için)
