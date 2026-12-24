#!/usr/bin/env bash
# Usage: finish.sh   (after package.sh)
# Adds the source of this commit and the checksums to $KEYRX_DIST.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

ver=$(version)
[ -d "$DIST_DIR" ] || die "$DIST_DIR does not exist; run package.sh first"
git -C "$REPO" archive --format=tar --prefix="keyrx-$ver/" HEAD |
    gzip -9n >"$DIST_DIR/keyrx-$ver-source.tar.gz"
# The list is left out of what find reads.
# shellcheck disable=SC2094
(
    cd "$DIST_DIR"
    find . -maxdepth 1 -type f ! -name SHA256SUMS -printf '%f\0' | LC_ALL=C sort -z |
        xargs -0 sha256sum >SHA256SUMS
)
ls -l "$DIST_DIR"
