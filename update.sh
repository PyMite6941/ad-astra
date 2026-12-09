#!/usr/bin/env bash
# Pull the latest Ad Astra from git and rebuild.
#
#   ./update.sh             fast-forward the current branch, then rebuild
#   ./update.sh --rust      also update the Rust toolchain (rustup update)
#   ./update.sh --test      also run the test suite after building
#
# Your own data is never touched: designs/, exports/, materials.json and
# settings.json are yours (the last three are not tracked by git).
# Before updating, export your work with F6 if you want a backup.

source "$(dirname "${BASH_SOURCE[0]}")/scripts/common.sh"

UPDATE_RUST=0
RUN_TESTS=0
for a in "$@"; do
    case "$a" in
        --rust) UPDATE_RUST=1 ;;
        --test) RUN_TESTS=1 ;;
        -h | --help)
            sed -n '2,11p' "$0"
            exit 0
            ;;
        *) die "unknown option: $a (try --help)" ;;
    esac
done

find_cargo || die "Rust is not installed; run ./install.sh first."
command -v git >/dev/null 2>&1 || die "git is not installed."
git rev-parse --is-inside-work-tree >/dev/null 2>&1 || die "$ROOT is not a git checkout, so there is nothing to pull."

# ---- 1. Toolchain ------------------------------------------------------------
if [ "$UPDATE_RUST" = 1 ]; then
    command -v rustup >/dev/null 2>&1 || die "rustup not found (Rust was not installed with rustup)."
    say "Updating Rust"
    rustup update stable
fi
check_rust_version

# ---- 2. Source -----------------------------------------------------------------
# Refuse to pull over uncommitted changes to tracked files rather than risk them.
if ! git diff --quiet || ! git diff --cached --quiet; then
    git status --short
    die "you have uncommitted changes (above). Commit or stash them, then run ./update.sh again."
fi

branch="$(git rev-parse --abbrev-ref HEAD)"
if ! git rev-parse --abbrev-ref --symbolic-full-name '@{u}' >/dev/null 2>&1; then
    die "branch '$branch' has no upstream to pull from (set one with: git push -u origin $branch)."
fi

before="$(git rev-parse HEAD)"
say "Fetching updates for '$branch'"
git fetch --quiet
if ! git merge --ff-only '@{u}'; then
    die "your branch and the remote have diverged; merge or rebase by hand, then run ./update.sh again."
fi
after="$(git rev-parse HEAD)"

if [ "$before" = "$after" ]; then
    say "Already up to date ($(git log -1 --format='%h %s'))"
else
    say "Updated $(git rev-parse --short "$before") → $(git rev-parse --short "$after"):"
    git log --oneline "$before..$after"
fi

# ---- 3. Rebuild ------------------------------------------------------------------
# Always rebuild: cheap when nothing changed, and it picks up a new toolchain.
build_release
if [ "$RUN_TESTS" = 1 ]; then
    say "Running tests"
    cargo test --locked
fi
# Refresh the launcher entry, if there is one (on macOS the app holds a copy of the binary).
case "$OS" in
    windows) entry="$(cygpath -u "${APPDATA:-}")/Microsoft/Windows/Start Menu/Programs/Ad Astra.lnk" ;;
    macos) entry="$HOME/Applications/Ad Astra.app" ;;
    *) entry="${XDG_DATA_HOME:-$HOME/.local/share}/applications/ad-astra.desktop" ;;
esac
if [ -e "$entry" ]; then
    bash scripts/shortcut.sh || warn "could not refresh the launcher shortcut"
fi
say "Done. Start it from your apps, or with ./run.sh"
