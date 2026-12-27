#!/usr/bin/env bash
# Usage: app-tests.sh [install]   Tests of the window: its parts, its core, and
# walks through its pages in a browser, on the real engine and a made-up service.
# "install" fetches the browser and what it needs first (CI: it may use sudo).
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
need wasm-pack "cargo install --locked wasm-pack --version $WASM_PACK_VERSION"
need pnpm "version $PNPM_VERSION"

cd "$REPO/next/app"
pnpm install --frozen-lockfile --reporter=append-only
if [ "${1:-}" = install ]; then pnpm exec playwright install --with-deps chromium; fi
pnpm run wasm
pnpm run check
# The walks go through this folder; an old one would be walked, too.
pnpm run build:demo
pnpm run walk
cd src-tauri/core
cargo test -j "$JOBS" --locked
