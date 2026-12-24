#!/usr/bin/env bash
# Usage: ui-walk.sh   Builds the engine for the web and walks the mockup pages
# in Google Chrome ($CHROME, default /usr/bin/google-chrome).
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
need wasm-pack "cargo install --locked wasm-pack --version $WASM_PACK_VERSION"
need node "Node.js 20 or newer"

cd "$REPO"
[ -d keyrx_ui/node_modules/playwright ] ||
    (cd keyrx_ui && PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD=1 npm ci --ignore-scripts --no-audit --no-fund)
next/ui-lab/build.sh --no-serve

port=$(python3 -I -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
python3 -I -m http.server "$port" --bind 127.0.0.1 --directory next/ui-lab >/dev/null 2>&1 &
server=$!
trap 'kill "$server" 2>/dev/null || true' EXIT
for _ in $(seq 50); do
    curl -sf -o /dev/null "http://127.0.0.1:$port/a/" && break
    sleep 0.1
done

# a and b take the page's address, explain takes the site's.
for page in a b; do
    echo "walk $page"
    timeout 300 node "next/ui-lab/$page/walk.test.mjs" "http://127.0.0.1:$port/$page/"
done
echo "walk explain"
timeout 300 node next/ui-lab/explain/walk.test.mjs "http://127.0.0.1:$port"
