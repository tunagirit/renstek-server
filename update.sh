#!/usr/bin/env bash
# Renstek uygulamalarını ve sunucuyu GitHub'daki son sürüme günceller, servisi yeniden başlatır.
set -euo pipefail
DIR="${RENSTEK_DIR:-$HOME/renstek}"
for r in renstek-server renstek-pms renstek-pos renstek-posm; do
  [ -d "$DIR/$r/.git" ] && git -C "$DIR/$r" pull --ff-only --quiet && echo "güncellendi: $r"
done
sudo systemctl restart renstek && echo "Renstek Server yeniden başlatıldı."
