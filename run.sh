#!/usr/bin/env bash
# Start Ad Astra (builds first if the source changed since the last build).
#
#   ./run.sh                                    start the app
#   ./run.sh --dev                              debug build (quicker to compile, slower to run)
#   ./run.sh -- --screenshot shot.png --view earth   pass options to the app
#
# Anything after "--" (or any option this script doesn't know) goes to the app.

source "$(dirname "${BASH_SOURCE[0]}")/scripts/common.sh"

PROFILE=release
APP_ARGS=()
while [ $# -gt 0 ]; do
    case "$1" in
        --dev) PROFILE=dev ;;
        -h | --help)
            sed -n '2,8p' "$0"
            exit 0
            ;;
        --)
            shift
            APP_ARGS+=("$@")
            break
            ;;
        *) APP_ARGS+=("$1") ;;
    esac
    shift
done

find_cargo || die "Rust is not installed; run ./install.sh first."

# cargo run only recompiles what changed, so this is fast after the first build.
# Run from the project folder so assets/, designs/ and settings.json are found.
if [ "$PROFILE" = release ]; then
    exec cargo run --release --locked -- "${APP_ARGS[@]+"${APP_ARGS[@]}"}"
else
    exec cargo run --locked -- "${APP_ARGS[@]+"${APP_ARGS[@]}"}"
fi
