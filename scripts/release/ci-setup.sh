#!/usr/bin/env bash
# Usage: ci-setup.sh [windows-target] [wasm] [cargo-xwin] [cargo-deny] [wasm-pack] [pnpm]
# Installs the pinned toolchain and tools on a CI runner (user-local, no root).
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

rustup toolchain install "$RUST_VERSION" --profile minimal -c rustfmt -c clippy -c rust-docs
rustup default "$RUST_VERSION"

install() { # tool version
    if "$1" --version 2>/dev/null | grep -qF "$2"; then return; fi
    cargo install --locked --force "$1" --version "$2"
}
for want in "$@"; do
    case $want in
        windows-target) rustup target add x86_64-pc-windows-msvc ;;
        wasm) rustup target add wasm32-unknown-unknown ;;
        cargo-xwin) install cargo-xwin "$CARGO_XWIN_VERSION" ;;
        cargo-deny) install cargo-deny "$CARGO_DENY_VERSION" ;;
        wasm-pack) install wasm-pack "$WASM_PACK_VERSION" ;;
        pnpm) npm install -g "pnpm@$PNPM_VERSION" ;;
        *) die "unknown tool '$want'" ;;
    esac
done
