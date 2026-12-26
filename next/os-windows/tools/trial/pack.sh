#!/bin/sh
# Puts the trial for a real PC together: pack.sh PROGRAMS OUT
#   PROGRAMS  what `build.sh people` made. The version for faults is refused.
#   OUT       gets the folder keyrx-trial and keyrx-trial.zip
set -eu
here=$(cd "$(dirname "$0")" && pwd)
programs=$1 out=$2/keyrx-trial
python3 "$here/../check_exe.py" "$programs/keyrx.exe" "$programs/keyrx-background.exe"
if [ -e "$out" ] || [ -e "$out.zip" ]; then echo "$out is there already"; exit 1; fi
mkdir -p "$out"
cp "$programs/keyrx.exe" "$programs/keyrx-background.exe" "$here"/*.cmd "$here/trial.ps1" \
  "$here/trial.toml" "$out/"
python3 "$here/../../../../scripts/guide.py" "$here/README.ja.md" "$out/README.html"
# By name: a Mac puts files of its own (._*) beside them on some disks.
(cd "$2" && python3 -m zipfile -c keyrx-trial.zip keyrx-trial/[!.]* && shasum -a 256 keyrx-trial.zip)
python3 -m zipfile -l "$out.zip"
