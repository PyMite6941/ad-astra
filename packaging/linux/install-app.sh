#!/usr/bin/env bash
# Installs the downloaded Ad Astra for the current user (no root needed).
#
#   ./install-app.sh              install or update
#   ./install-app.sh --uninstall  remove the app (your designs and settings stay)
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DEST="$HOME/.local/opt/ad-astra"

if [ "${1:-}" = --uninstall ]; then
    bash "$HERE/register.sh" remove
    rm -rf "$DEST"
    echo "Ad Astra removed. Your work is still in ${XDG_DATA_HOME:-$HOME/.local/share}/Ad Astra"
    exit 0
fi

if [ "$HERE" != "$DEST" ]; then
    [ -x "$HERE/ad-astra" ] && [ -d "$HERE/assets" ] || { echo "error: run this from the extracted download" >&2; exit 1; }
    # Copy first and swap after, so a failed copy can't leave a half-installed app.
    mkdir -p "$(dirname "$DEST")"
    rm -rf "$DEST.new"
    cp -R "$HERE" "$DEST.new"
    rm -rf "$DEST"
    mv "$DEST.new" "$DEST"
fi
bash "$DEST/register.sh" add "$DEST/ad-astra" "$DEST/assets/icon/ad-astra-256.png"
echo "Installed. Find Ad Astra in your applications menu; right-click it to pin it."
