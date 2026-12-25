#!/usr/bin/env bash
# Usage: all.sh [linux|windows ...]   (default: both)
# A whole release from a clean tree: build, packages, source, checksums, check.
# Publishes nothing.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

targets=("$@")
[ ${#targets[@]} -gt 0 ] || targets=(linux windows)
rm -rf "$DIST_DIR"
for os in "${targets[@]}"; do
    "$RELEASE_DIR/build.sh" "$os"
    "$RELEASE_DIR/package.sh" "$os"
done
"$RELEASE_DIR/finish.sh"
commit >"$STAGE_DIR/commit"
"$RELEASE_DIR/check.sh" "$DIST_DIR"
