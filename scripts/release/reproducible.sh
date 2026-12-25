#!/usr/bin/env bash
# Usage: reproducible.sh [linux|windows ...]   (default: both, after all.sh)
# Makes the release again from a copy of the commit in another folder and
# compares every finished file with those in $KEYRX_DIST. Downloads are shared.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

[ -z "$(git -C "$REPO" status --porcelain)" ] || die "commit first: the copy is made from HEAD"
[ -f "$DIST_DIR/SHA256SUMS" ] || die "run all.sh first"
grep -qF "$(git -C "$REPO" rev-parse HEAD)" "$STAGE_DIR/commit" 2>/dev/null ||
    die "$DIST_DIR is from another commit; run all.sh again"
# Not in /tmp, which may be small or kept in memory.
tmp=$(mktemp -d "$REPO/target/again-XXXXXX")
trap 'rm -rf "$tmp"' EXIT
git clone -q --no-hardlinks "$REPO" "$tmp/copy"
git -C "$tmp/copy" checkout -q --detach "$(git -C "$REPO" rev-parse HEAD)"

KEYRX_BUILD_DIR=$tmp/copy/target/build KEYRX_DIST=$tmp/dist \
    KEYRX_CACHE_DIR=${KEYRX_CACHE_DIR:-$BUILD_DIR/cache} \
    "$tmp/copy/scripts/release/all.sh" "$@" >"$tmp/log" 2>&1 ||
    { tail -30 "$tmp/log"; die "the second build failed"; }

differ=0
for f in "$DIST_DIR"/*; do
    name=$(basename "$f")
    if cmp -s "$f" "$tmp/dist/$name"; then
        echo "same      $(sha256sum "$f" | cut -c1-16)  $name"
    else
        echo "DIFFERENT                   $name"
        differ=1
    fi
done
[ $differ -eq 0 ] || die "the builds differ"
echo "reproducible: the same files from two folders"
