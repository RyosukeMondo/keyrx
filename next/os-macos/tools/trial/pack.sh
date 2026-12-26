#!/bin/sh
# Puts the trial for a real Mac together: pack.sh OUT. Builds the app. OUT must
# not be there; not on exFAT, which has no place for the marks of a signed app.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
[ ! -e "$1" ] || { echo "$1 is there already"; exit 1; }
"$here/../bundle.sh" "$1"
cp "$here"/*.command "$here/common.sh" "$here/trial.toml" "$1/"
python3 "$here/../../../../scripts/guide.py" "$here/README.ja.md" "$1/README.html"
git -C "$here" log -1 --format=%H > "$1/commit.txt"
codesign --verify --strict "$1/keyrx service.app"
ls "$1"
