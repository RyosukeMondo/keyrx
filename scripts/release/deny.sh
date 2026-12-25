#!/usr/bin/env bash
# Usage: deny.sh   Licences, advisories and sources of what next/* depends on.
# The old crates are left out; keyrx-migrate goes with them.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
"$RELEASE_DIR/own-licences.sh"
need cargo-deny "cargo install --locked cargo-deny --version $CARGO_DENY_VERSION"

cd "$REPO"
excluded=(--exclude keyrx-migrate)
for old in keyrx_core keyrx_compiler keyrx_daemon; do
    [ -d "$old" ] && excluded+=(--exclude "$old")
done
cargo deny --workspace "${excluded[@]}" --locked --config "$RELEASE_DIR/deny.toml" check "$@"
# The window is a workspace of its own.
cargo deny --manifest-path "$APP_DIR/src-tauri/Cargo.toml" --workspace --locked \
    --config "$RELEASE_DIR/deny.toml" check "$@"
