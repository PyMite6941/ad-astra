#!/usr/bin/env bash
# First-time setup: checks Rust and system libraries, then builds Ad Astra.
#
#   ./install.sh            check everything and build
#   ./install.sh --test     also run the test suite
#   ./install.sh --no-shortcut   don't add it to the Start menu / app launcher
#   ./install.sh --yes      don't ask before installing Rust (Linux/macOS)
#
# On Windows, run it from Git Bash.

source "$(dirname "${BASH_SOURCE[0]}")/scripts/common.sh"

RUN_TESTS=0
ASSUME_YES=0
SHORTCUT=1
for a in "$@"; do
    case "$a" in
        --test) RUN_TESTS=1 ;;
        --no-shortcut) SHORTCUT=0 ;;
        --yes | -y) ASSUME_YES=1 ;;
        -h | --help)
            sed -n '2,9p' "$0"
            exit 0
            ;;
        *) die "unknown option: $a (try --help)" ;;
    esac
done

# ---- 1. Rust --------------------------------------------------------------
if ! find_cargo; then
    if [ "$OS" = windows ]; then
        die "Rust is not installed. Get rustup-init.exe from https://rustup.rs, run it (default options), then reopen Git Bash and run ./install.sh again."
    fi
    say "Rust is not installed. It is installed with rustup from https://rustup.rs (into ~/.cargo, no admin rights)."
    if [ "$ASSUME_YES" != 1 ]; then
        read -r -p "Install Rust now? [y/N] " ans
        [[ "$ans" =~ ^[Yy] ]] || die "Rust is needed to build Ad Astra."
    fi
    command -v curl >/dev/null 2>&1 || die "curl is needed to download rustup."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    find_cargo || die "rustup finished but cargo is still not on PATH; open a new terminal and retry."
fi
say "$(rustc --version)"
check_rust_version

# ---- 2. System libraries (Linux only) --------------------------------------
# Bevy needs ALSA (audio) and udev (gamepads) headers on Linux, found via pkg-config.
if [ "$OS" = linux ]; then
    missing=()
    command -v pkg-config >/dev/null 2>&1 || missing+=(pkg-config)
    if command -v pkg-config >/dev/null 2>&1; then
        pkg-config --exists alsa || missing+=(alsa)
        pkg-config --exists libudev || missing+=(udev)
    fi
    if [ ${#missing[@]} -gt 0 ]; then
        warn "missing build libraries: ${missing[*]}"
        if command -v apt-get >/dev/null 2>&1; then
            echo "  sudo apt-get install -y g++ pkg-config libx11-dev libasound2-dev libudev-dev libxkbcommon-x11-0 libwayland-dev libxkbcommon-dev"
        elif command -v dnf >/dev/null 2>&1; then
            echo "  sudo dnf install -y gcc-c++ pkgconf alsa-lib-devel systemd-devel libxkbcommon-devel wayland-devel"
        elif command -v pacman >/dev/null 2>&1; then
            echo "  sudo pacman -S --needed base-devel pkgconf alsa-lib systemd-libs libxkbcommon wayland"
        else
            echo "  see https://github.com/bevyengine/bevy/blob/main/docs/linux_dependencies.md"
        fi
        die "install the libraries above, then run ./install.sh again."
    fi
fi

# ---- 3. Project files ------------------------------------------------------
[ -d assets/textures ] || die "assets/textures is missing; the planet textures are part of the repository (re-clone or git checkout assets)."

# ---- 4. Build ----------------------------------------------------------------
build_release
if [ "$RUN_TESTS" = 1 ]; then
    say "Running tests"
    cargo test --locked
fi

if [ "$SHORTCUT" = 1 ]; then
    bash scripts/shortcut.sh || warn "could not add the launcher shortcut; ./run.sh still works"
fi

say "Installed. Start it from your apps, or with ./run.sh"
echo "    binary: $EXE"
echo "    your data stays in this folder: designs/, exports/, materials.json, settings.json"
