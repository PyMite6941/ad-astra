#!/usr/bin/env bash
# Put Ad Astra in (or take it out of) the Linux applications menu, for this user.
#
#   register.sh add /path/to/ad-astra /path/to/icon-256.png
#   register.sh remove
#
# Uses the freedesktop.org standard, so it works in GNOME, KDE, XFCE, Cinnamon…
# The file name "ad-astra.desktop" and StartupWMClass must match the window name
# set in src/app/mod.rs: that is how the dock links a running window to its pin.
set -euo pipefail

DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
ENTRY="$DATA/applications/ad-astra.desktop"
ICON="$DATA/icons/hicolor/256x256/apps/ad-astra.png"

refresh() { # menus notice by themselves sooner or later; this makes it immediate
    update-desktop-database "$DATA/applications" >/dev/null 2>&1 || true
    gtk-update-icon-cache -q -t "$DATA/icons/hicolor" >/dev/null 2>&1 || true
}

case "${1:-}" in
    add)
        exe="$(readlink -f "$2")"
        [ -x "$exe" ] || { echo "error: $exe is not an executable" >&2; exit 1; }
        case "$exe" in *[\"\\\`\$%]*)
            echo "error: the path $exe contains a character that menu entries can't hold" >&2
            exit 1 ;;
        esac
        mkdir -p "$(dirname "$ENTRY")" "$(dirname "$ICON")"
        cp "$3" "$ICON"
        cat > "$ENTRY" <<EOF
[Desktop Entry]
Type=Application
Version=1.0
Name=Ad Astra
Comment=Solar-system, spacecraft and base simulation workbench
Exec="$exe"
Icon=ad-astra
Terminal=false
Categories=Education;Astronomy;
Keywords=space;simulation;rocket;planet;
StartupWMClass=ad-astra
EOF
        refresh
        ;;
    remove)
        rm -f "$ENTRY" "$ICON"
        refresh
        ;;
    *)
        sed -n '2,6p' "$0"
        exit 2
        ;;
esac
