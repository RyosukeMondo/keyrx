#!/bin/sh
# SPDX-License-Identifier: MIT OR AGPL-3.0-or-later
# sign.sh must refuse a place where the key could leave this machine, before it
# makes one. Needs none of its tools.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/repo" "$work/repo/.git"
ln -s "$work/a" "$work/link"
mkdir "$work/a"
refuse() {
    if "$here/../vm/sign.sh" "$work/built" "$1" "$2" >"$work/said" 2>&1; then echo "not refused: $1 $2"; exit 1; fi
    grep -q "$3" "$work/said" || { echo "refused for another reason: $1 $2"; cat "$work/said"; exit 1; }
    [ -z "$(find "$work" -name '*.key' -o -name '*.pem')" ] || { echo "a key was made"; exit 1; }
}
refuse "$work/a" "$work/a" apart
refuse "$work/a/keys" "$work/a" apart
refuse "$work/a" "$work/a/out" apart
refuse "$work/link" "$work/a" apart
refuse "$work/repo/keys" "$work/out" repository
# Only the beginning of the name is the same: goes on to the missing driver.
if "$here/../vm/sign.sh" "$work/built" "$work/b" "$work/b-out" >"$work/said" 2>&1; then echo "signed nothing?"; exit 1; fi
! grep -q apart "$work/said" || { echo "b and b-out are apart"; exit 1; }
echo "sign.sh: ok, 5 refusals"
