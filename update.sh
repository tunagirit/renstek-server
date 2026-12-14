#!/usr/bin/env bash
# Renstek uygulamalarını ve sunucuyu GitHub'daki son sürüme günceller, sunucuyu yeniden başlatır.
# Verilere (data klasörü) dokunmaz. Kullanım:  bash ~/renstek/renstek-server/update.sh
set -euo pipefail
DIR="${RENSTEK_DIR:-$(cd "$(dirname "$0")/.." && pwd)}"
for r in renstek-server renstek-pms renstek-pos renstek-posm; do
  if [ -d "$DIR/$r/.git" ]; then git -C "$DIR/$r" pull --ff-only --quiet && echo "güncellendi: $r"; fi
done
if [ -f /etc/systemd/system/renstek.service ]; then
  if [ "$(id -u)" -eq 0 ]; then systemctl restart renstek; else sudo systemctl restart renstek; fi
elif [ -x "$DIR/renstek-start.sh" ]; then
  "$DIR/renstek-start.sh" >/dev/null
else
  echo "Servis bulunamadı; sunucuyu elle yeniden başlatın."; exit 0
fi
echo "Renstek Server yeniden başlatıldı."
