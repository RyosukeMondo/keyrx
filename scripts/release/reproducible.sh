#!/usr/bin/env bash
# Usage: reproducible.sh [linux|windows ...]   (default: both)
# Makes the release twice, from this folder and from a copy of the commit in
# another folder, and compares every finished file.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

[ -z "$(git -C "$REPO" status --porcelain)" ] || die "commit first: the copy is made from HEAD"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git clone -q --no-hardlinks "$REPO" "$tmp/copy"
git -C "$tmp/copy" checkout -q --detach "$(git -C "$REPO" rev-parse HEAD)"

KEYRX_BUILD_DIR=$tmp/build1 KEYRX_DIST=$tmp/one "$RELEASE_DIR/all.sh" "$@" >"$tmp/one.log" 2>&1 ||
    { tail -20 "$tmp/one.log"; die "first build failed"; }
KEYRX_BUILD_DIR=$tmp/copy/target/build2 KEYRX_DIST=$tmp/two "$tmp/copy/scripts/release/all.sh" "$@" \
    >"$tmp/two.log" 2>&1 || { tail -20 "$tmp/two.log"; die "second build failed"; }

differ=0
for f in "$tmp"/one/*; do
    name=$(basename "$f")
    if cmp -s "$f" "$tmp/two/$name"; then
        echo "same      $(sha256sum "$f" | cut -c1-16)  $name"
    else
        echo "DIFFERENT                   $name"
        differ=1
    fi
done
[ $differ -eq 0 ] || die "the builds differ"
echo "reproducible: the same files from two folders"
