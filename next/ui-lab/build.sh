#!/bin/sh
# Builds the engine the pages use, then serves them on http://127.0.0.1:8931
set -eu
cd "$(dirname "$0")"
wasm-pack build --release --target web --out-dir ../ui-lab/shared/engine ../web
[ "${1:-}" = "--no-serve" ] || exec python3 -m http.server "${PORT:-8931}" --bind 127.0.0.1
