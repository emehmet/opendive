#!/bin/bash
# Mac için yerel derleme: kaynaktan derler, sabit bir sertifikayla imzalar, /Applications'a kurar.
# macOS ekran kaydı ve erişilebilirlik izinlerini imzaya bağlar. İmzasız derlemede imza her
# seferinde değişir ve izinler sıfırlanır; aynı sertifikayla imzalanınca izinler kalır.
# Kullanım: scripts/mac-yerel.sh            (Anahtar Zinciri'ndeki ilk "Developer ID Application")
#           OPENDIVE_SIGN_ID="..." scripts/mac-yerel.sh
set -euo pipefail
cd "$(dirname "$0")/.."
KIMLIK="${OPENDIVE_SIGN_ID:-$(security find-identity -v -p codesigning | awk '/Developer ID Application/ {print $2; exit}')}"
[ -n "$KIMLIK" ] || { echo "İmza sertifikası bulunamadı. OPENDIVE_SIGN_ID ile verin." >&2; exit 1; }
HEDEF=/Applications/OpenDive.app

[ -d node_modules ] || npm ci --ignore-scripts
npm run tauri build -- --bundles app -- --locked
PAKET="${CARGO_TARGET_DIR:-src-tauri/target}/release/bundle/macos/OpenDive.app"

# Yalnız bu Mac için: zaman damgası ve noter onayı yok, dağıtıma uygun değildir.
codesign --force --timestamp=none --sign "$KIMLIK" --identifier io.opendive.desktop "$PAKET"
codesign --verify --strict "$PAKET"

if pgrep -f "$HEDEF/Contents/MacOS/opendive" >/dev/null; then
  pkill -f "$HEDEF/Contents/MacOS/opendive"; sleep 2
fi
rm -rf "$HEDEF"
ditto "$PAKET" "$HEDEF"
rm -rf "$PAKET"   # aynı kimlikle ikinci kopya kalırsa macOS izni yanlış kopyaya bağlayabilir
codesign -d -r- "$HEDEF" 2>&1 | grep designated
echo "Kuruldu: $HEDEF"
