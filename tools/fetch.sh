#!/usr/bin/env bash
# =====================================================================
#  Renstek Server programını ve cihaz uygulamalarını GitHub Releases'ten indirir.
#  - Sunucu: bu bilgisayarın işlemcisine uygun tek dosya (SHA-256 ile doğrulanır)
#  - Cihaz uygulamaları: Android APK ve Windows kurulumları → <veri>/downloads
#    (telefon ve kasalar bunları sunucunun ana sayfasından indirir)
#  Kullanım: bash tools/fetch.sh [renstek klasörü]    install.sh ve update.sh bunu çağırır.
# =====================================================================
set -euo pipefail
DIR="${1:-$(cd "$(dirname "$0")/../.." && pwd)}"
GH="https://github.com/tunagirit"
API="https://api.github.com/repos/tunagirit"

# Linux (Raspberry Pi, Android/Termux dahil: statik program her Linux çekirdeğinde çalışır) ve macOS
case "$(uname -s)/$(uname -m)" in
  Darwin/arm64)                A=macos-arm64 ;;
  Darwin/x86_64)               A=macos-x64 ;;
  */x86_64|*/amd64)            A=linux-x64 ;;
  */aarch64|*/arm64)           A=linux-arm64 ;;
  */armv7l|*/armv8l|*/armv6l)  A=linux-armv7 ;;
  *) echo "Bu sistem için hazır sunucu yok: $(uname -s) $(uname -m)" >&2; exit 2 ;;
esac
sha256() { if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1"; else shasum -a 256 "$1"; fi | awk '{print $1}'; }

# ---------- sunucu programı ----------
BIN="$DIR/renstek-server/renstek-server"
TMP="$(mktemp -d "${TMPDIR:-/tmp}/renstek.XXXXXX")"; trap 'rm -rf "$TMP"' EXIT
REL="$GH/renstek-server/releases/latest/download"
curl -fsSL "$REL/renstek-server-$A" -o "$TMP/renstek-server" || { echo "Sunucu programı indirilemedi ($A)." >&2; exit 3; }
curl -fsSL "$REL/SHA256SUMS" -o "$TMP/SHA256SUMS" || { echo "SHA256SUMS indirilemedi." >&2; exit 3; }
want="$(grep " renstek-server-$A\$" "$TMP/SHA256SUMS" | awk '{print $1}')"
have="$(sha256 "$TMP/renstek-server")"
[ -n "$want" ] && [ "$want" = "$have" ] || { echo "Sunucu programı doğrulanamadı (SHA-256)." >&2; exit 3; }
chmod +x "$TMP/renstek-server"
new="$("$TMP/renstek-server" --version)"
old="$([ -x "$BIN" ] && "$BIN" --version 2>/dev/null || echo yok)"
mv -f "$TMP/renstek-server" "$BIN"
[ "$new" = "$old" ] && echo "sunucu:      v$new (güncel)" || echo "sunucu:      v$old → v$new"

# ---------- cihaz uygulamaları (APK / EXE) ----------
DL="$DIR/data/downloads"; mkdir -p "$DL"
for r in pms pmsm pos posm launcher; do
  urls="$(curl -fsSL "$API/renstek-$r/releases/latest" 2>/dev/null | grep -oE '"browser_download_url": *"[^"]+\.(apk|exe|msi|dmg|AppImage|deb)"' | sed -E 's/.*"(https[^"]+)"/\1/' || true)"
  [ -n "$urls" ] || continue
  keep=""
  for u in $urls; do
    f="$(basename "$u")"; keep="$keep $f"
    if [ ! -s "$DL/$f" ]; then curl -fsSL "$u" -o "$DL/$f.part" && mv -f "$DL/$f.part" "$DL/$f" && echo "uygulama:    $f"; fi
  done
  # aynı uygulamanın eski sürümlerini sil
  for old in "$DL"/renstek-$r-*; do
    [ -e "$old" ] || continue
    case " $keep " in *" $(basename "$old") "*) ;; *) rm -f "$old" ;; esac
  done
done
exit 0
