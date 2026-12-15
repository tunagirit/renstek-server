#!/usr/bin/env bash
# Renstek uygulamalarını, sunucu programını ve cihaz uygulamalarını (APK/EXE) GitHub'daki son sürüme
# günceller, sunucuyu yeniden başlatır. Verilere (data klasörü) dokunmaz.
# Kullanım:  bash ~/renstek/renstek-server/update.sh
set -euo pipefail
DIR="${RENSTEK_DIR:-$(cd "$(dirname "$0")/.." && pwd)}"
for r in renstek-server renstek-pms renstek-pos renstek-posm; do
  if [ -d "$DIR/$r/.git" ]; then git -C "$DIR/$r" pull --ff-only --quiet && echo "güncellendi: $r"; fi
done
bash "$DIR/renstek-server/tools/fetch.sh" "$DIR"

SUDO=""; [ "$(id -u)" -eq 0 ] || SUDO="sudo"
UNIT=/etc/systemd/system/renstek.service
if [ -f "$UNIT" ]; then
  # Node.js sürümünden (v1.x) geçiş: servis artık tek dosyalık sunucu programını çalıştırır
  if grep -q 'server\.js' "$UNIT"; then
    $SUDO sed -i "s#^ExecStart=.*#ExecStart=$DIR/renstek-server/renstek-server#" "$UNIT"
    $SUDO systemctl daemon-reload
    echo "servis:      Node.js yerine yeni sunucu programı kullanılıyor"
  fi
  $SUDO systemctl restart renstek
elif [ -x "$DIR/renstek-start.sh" ]; then
  if grep -q 'server\.js' "$DIR/renstek-start.sh"; then
    echo "Başlatma betiği eski sürümden kalma; kurulum komutunu bir kez daha çalıştırın:"
    echo "  curl -fsSL https://raw.githubusercontent.com/tunagirit/renstek-server/main/install.sh | bash"
    exit 1
  fi
  "$DIR/renstek-start.sh" >/dev/null
else
  echo "Servis bulunamadı; sunucuyu elle yeniden başlatın."; exit 0
fi
echo "Renstek Server yeniden başlatıldı."
