# Shared by install.sh, update.sh and run.sh. Not meant to be run directly.
#
# Sets:
#   ROOT              the project folder (where Cargo.toml is)
#   OS                windows | linux | macos | other
#   CARGO_TARGET_DIR  where builds go (exported, so cargo uses it)
#   EXE               the release binary inside it

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

case "$(uname -s)" in
    MINGW* | MSYS* | CYGWIN*) OS=windows ;;
    Linux*) OS=linux ;;
    Darwin*) OS=macos ;;
    *) OS=other ;;
esac

# .cargo/config.toml sends builds to C:/cargo-target/ad-astra, which keeps the
# multi-GB build folder out of OneDrive on Windows. That path means nothing on
# Linux/macOS, so there we use a cache folder instead. An existing
# CARGO_TARGET_DIR from your environment always wins.
if [ -z "${CARGO_TARGET_DIR:-}" ]; then
    if [ "$OS" = windows ]; then
        CARGO_TARGET_DIR="C:/cargo-target/ad-astra"
    else
        CARGO_TARGET_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/cargo-target/ad-astra"
    fi
fi
export CARGO_TARGET_DIR

EXE="$CARGO_TARGET_DIR/release/ad-astra"
[ "$OS" = windows ] && EXE="$EXE.exe"

# Minimum Rust: edition 2024 needs 1.85.
MIN_RUST_MINOR=85

say() { printf '\033[1;36m==>\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33mwarning:\033[0m %s\n' "$*" >&2; }
die() {
    printf '\033[1;31merror:\033[0m %s\n' "$*" >&2
    exit 1
}

# Make cargo visible in this shell if rustup installed it but PATH wasn't reloaded.
find_cargo() {
    if ! command -v cargo >/dev/null 2>&1 && [ -f "$HOME/.cargo/env" ]; then
        # shellcheck disable=SC1091
        . "$HOME/.cargo/env"
    fi
    command -v cargo >/dev/null 2>&1
}

rust_minor() {
    rustc --version | sed -E 's/^rustc 1\.([0-9]+).*/\1/'
}

check_rust_version() {
    local minor
    minor="$(rust_minor)"
    if [ "$minor" -lt "$MIN_RUST_MINOR" ] 2>/dev/null; then
        die "Rust 1.$minor is too old (need 1.$MIN_RUST_MINOR+). Run: rustup update"
    fi
}

build_release() {
    say "Building release (first build takes a long time; later ones are quick)"
    say "Build folder: $CARGO_TARGET_DIR"
    cargo build --release --locked
}
