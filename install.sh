#!/usr/bin/env bash
# Renstek Server kurulumu — Raspberry Pi OS (64-bit) ve diğer Debian/Ubuntu sistemleri
# Kullanım:  bash install.sh          (varsayılan klasör ~/renstek, port 3000)
#            PORT=8080 bash install.sh
set -euo pipefail

DIR="${RENSTEK_DIR:-$HOME/renstek}"
PORT="${PORT:-3000}"
REPOS="renstek-server renstek-pms renstek-pos renstek-posm"
GH="https://github.com/tunagirit"

say() { printf '\n\033[1;38;5;208m▸ %s\033[0m\n' "$*"; }

node_ok() { command -v node >/dev/null 2>&1 && node -e 'const [a,b]=process.versions.node.split(".").map(Number);process.exit(a>22||(a===22&&b>=13)?0:1)'; }

say "Gerekli paketler kontrol ediliyor"
if ! command -v git >/dev/null 2>&1 || ! command -v curl >/dev/null 2>&1; then
  sudo apt-get update -y && sudo apt-get install -y git curl ca-certificates
fi
if ! node_ok; then
  say "Node.js 22 kuruluyor (NodeSource)"
  curl -fsSL https://deb.nodesource.com/setup_22.x | sudo -E bash -
  sudo apt-get install -y nodejs
fi
node_ok || { echo "Node.js 22.13 veya üstü kurulamadı. Mevcut: $(node -v 2>/dev/null || echo yok)"; exit 1; }
echo "Node.js $(node -v)"

say "Uygulamalar indiriliyor: $DIR"
mkdir -p "$DIR/data"
for r in $REPOS; do
  if [ -d "$DIR/$r/.git" ]; then git -C "$DIR/$r" pull --ff-only --quiet && echo "güncellendi: $r"
  else git clone --quiet --depth 1 "$GH/$r" "$DIR/$r" && echo "indirildi:   $r"; fi
done

say "Sistem servisi kuruluyor (açılışta otomatik başlar)"
sudo tee /etc/systemd/system/renstek.service >/dev/null <<UNIT
[Unit]
Description=Renstek Server
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=$USER
WorkingDirectory=$DIR/renstek-server
Environment=PORT=$PORT
Environment=APPS_DIR=$DIR
Environment=DATA_DIR=$DIR/data
ExecStart=$(command -v node) --disable-warning=ExperimentalWarning server.js
Restart=always
RestartSec=3

[Install]
WantedBy=multi-user.target
UNIT
sudo systemctl daemon-reload
sudo systemctl enable --quiet renstek
sudo systemctl restart renstek
sleep 2

if systemctl is-active --quiet renstek; then
  say "Renstek Server çalışıyor"
  for ip in $(hostname -I); do case "$ip" in *:*) ;; *) echo "  http://$ip:$PORT/";; esac; done
  echo "  http://$(hostname).local:$PORT/"
  echo
  echo "Telefon ve bilgisayarlar aynı Wi-Fi ağındayken bu adreslerden birini açın."
  echo "Veriler: $DIR/data   ·   Günlük: journalctl -u renstek -f"
else
  echo "Servis başlatılamadı. Ayrıntı için: journalctl -u renstek -n 50"; exit 1
fi
