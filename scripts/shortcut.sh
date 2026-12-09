#!/usr/bin/env bash
# Add the source-built Ad Astra to this computer's app launcher, so it can be
# pinned like any other app. install.sh and update.sh run this for you.
#
#   scripts/shortcut.sh            add or refresh
#   scripts/shortcut.sh --remove   take it out again (nothing else is deleted)
#
#   Windows  Start menu shortcut     → right-click → Pin to taskbar
#   macOS    ~/Applications app      → drag to the Dock, or Options → Keep in Dock
#   Linux    applications menu entry → right-click → Pin / Add to favorites

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"

MODE="${1:-add}"
case "$MODE" in add | --remove) ;; *) die "unknown option: $MODE (only --remove)" ;; esac
[ "$MODE" = --remove ] || [ -f "$EXE" ] || die "not built yet: $EXE (run ./install.sh)"

case "$OS" in
    windows)
        # Values go through the environment so spaces and accents in paths survive.
        AD_MODE="$MODE" AD_EXE="$(cygpath -aw "$EXE")" AD_DIR="$(cygpath -aw "$ROOT")" \
            powershell.exe -NoProfile -NonInteractive -Command '
            $ErrorActionPreference = "Stop"
            $lnk = Join-Path ([Environment]::GetFolderPath("Programs")) "Ad Astra.lnk"
            if ($env:AD_MODE -eq "--remove") { if (Test-Path $lnk) { Remove-Item $lnk }; exit 0 }
            $s = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk)
            $s.TargetPath = $env:AD_EXE
            $s.WorkingDirectory = Split-Path $env:AD_EXE
            $s.IconLocation = "$env:AD_EXE,0"
            $s.Description = "Solar-system, spacecraft and base simulation workbench"
            $s.Save()'
        hint="Start menu: search for Ad Astra, right-click, Pin to taskbar"
        ;;
    macos)
        app="$HOME/Applications/Ad Astra.app"
        if [ "$MODE" = --remove ]; then
            rm -rf "$app"
        else
            mkdir -p "$HOME/Applications"
            version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
            bash packaging/macos/make-app.sh "$EXE" "$app" "$version"
        fi
        hint="open ~/Applications and drag Ad Astra to the Dock"
        ;;
    linux)
        if [ "$MODE" = --remove ]; then
            bash packaging/linux/register.sh remove
        else
            bash packaging/linux/register.sh add "$EXE" assets/icon/ad-astra-256.png
        fi
        hint="applications menu: right-click Ad Astra to pin it"
        ;;
    *) die "don't know how to add a launcher on this system" ;;
esac

if [ "$MODE" = --remove ]; then say "Launcher entry removed"; else say "Added to your apps ($hint)"; fi
