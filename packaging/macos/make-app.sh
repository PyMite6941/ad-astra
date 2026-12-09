#!/usr/bin/env bash
# Build "Ad Astra.app" around a compiled binary (macOS only).
#
#   make-app.sh BINARY OUT.app VERSION [RESOURCES_DIR]
#
# RESOURCES_DIR's contents (assets/, README.md, docs/) go into Contents/Resources.
# Leave it out for a source build: the binary then uses the project folder.
set -euo pipefail

BIN="$1" APP="$2" VERSION="$3" RES="${4:-}"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
case "$APP" in *.app) ;; *) echo "error: output must end in .app" >&2; exit 1 ;; esac

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/ad-astra"
chmod +x "$APP/Contents/MacOS/ad-astra"
cp "$HERE/ad-astra.icns" "$APP/Contents/Resources/"
[ -z "$RES" ] || cp -R "$RES"/. "$APP/Contents/Resources/"
sed "s/@VERSION@/$VERSION/" "$HERE/Info.plist" > "$APP/Contents/Info.plist"

# Ad-hoc signature: Apple Silicon refuses to run unsigned code. It is not an
# Apple Developer ID, so downloads still get the "unidentified developer" prompt.
if command -v codesign >/dev/null 2>&1; then
    codesign --force --sign - "$APP"
fi
