#!/usr/bin/env bash
# Usage: next-packages.sh linux|windows|macos
# "-p NAME" for every next/* crate that builds and tests on that system: the
# other systems' next/os-* crates and the app (build-app.sh) are left out.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

[ $# -eq 1 ] || die "usage: next-packages.sh linux|windows|macos"
os=$1
# Windows runners may only know it as "python".
python=$(command -v python3 || command -v python) || die "Python 3 is not installed"
(cd "$REPO" && cargo metadata --format-version 1 --no-deps --locked) | "$python" -I -c '
import json, sys
os_name = sys.argv[1]
for package in json.load(sys.stdin)["packages"]:
    parts = package["manifest_path"].replace("\\", "/").split("/")
    if "next" not in parts:
        continue
    folder = parts[parts.index("next") + 1]
    # "os-windows-probe" is a Windows crate, too.
    other = folder.startswith("os-") and folder.split("-")[1] != os_name
    if folder == "app" or other:
        continue
    if os_name != "linux" and folder == "migrate":
        continue  # checks against the old compiler; Linux covers it
    print("-p")
    print(package["name"])
' "$os"
