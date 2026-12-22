#!/usr/bin/env bash
# Build the browser version into webpage/dist (then deploy that folder anywhere static).
#
#   scripts/build-web.sh
#
# Needs: rustup target add wasm32-unknown-unknown
#        wasm-bindgen-cli at the same version as the wasm-bindgen in Cargo.lock
#        Node 20+ and npm
#        wasm-opt (binaryen), optional: makes the download smaller
# The first build compiles Bevy for the web: as long as the first desktop build.

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"

want="$(grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | sed -n 's/^version = "\(.*\)"/\1/p')"
have="$(wasm-bindgen --version 2>/dev/null | awk '{print $2}')"
[ "$have" = "$want" ] || die "need wasm-bindgen-cli $want (have: ${have:-none}). Install: cargo install wasm-bindgen-cli --version $want"
rustup target list --installed 2>/dev/null | grep -q wasm32-unknown-unknown ||
    die "missing the web target. Install: rustup target add wasm32-unknown-unknown"

say "Compiling for the web"
cargo build --locked --profile web --target wasm32-unknown-unknown --bin ad-astra

pkg=webpage/public/pkg
rm -rf "$pkg"
wasm-bindgen --target web --no-typescript --out-dir "$pkg" --out-name ad-astra \
    "$CARGO_TARGET_DIR/wasm32-unknown-unknown/web/ad-astra.wasm"

if command -v wasm-opt >/dev/null 2>&1; then
    say "Shrinking with wasm-opt"
    wasm-opt -Os --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
        --enable-mutable-globals --enable-reference-types --enable-multivalue \
        -o "$pkg/ad-astra_bg.wasm" "$pkg/ad-astra_bg.wasm"
else
    warn "wasm-opt not found; the download will be larger"
fi

say "Building the page"
cd webpage
npm ci --no-audit --no-fund
npm run build
say "Done: webpage/dist ($(du -sh dist | cut -f1))"
