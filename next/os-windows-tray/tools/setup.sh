#!/usr/bin/env bash
# setup.sh PROGRAMS OUT.exe [SETTINGS.toml]
# One installer with the programs in the folder PROGRAMS (keyrx.exe,
# keyrx-background.exe, keyrx-tray.exe), and the settings file, if one is given,
# for a user who has none. The release has its own way: docs/rebuild/23-release.md.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=../../../scripts/release/lib.sh
source "$here/../../../scripts/release/lib.sh"
# shellcheck source=../../../scripts/release/tools.sh
source "$RELEASE_DIR/tools.sh"
programs=$(cd "$1" && pwd) out=$2 settings=${3:-}
names=(keyrx.exe keyrx-background.exe keyrx-tray.exe)
(cd "$programs" && python3 "$here/../../os-windows/tools/check_exe.py" "${names[@]}" >&2)

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/payload"
for name in "${names[@]}"; do cp "$programs/$name" "$work/payload/"; done
cp "$REPO/LICENSE" "$work/payload/"
cp "$RELEASE_DIR/installer.nsi" "$work/"
(cd "$work/payload" && find . -type f | sed 's|^\./||' | sort >../files.txt)
: >"$work/dirs.txt"
python3 -I "$RELEASE_DIR/nsis_lists.py" "$work"
ver=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$REPO/Cargo.toml" | head -1)
options=(-V2 "-DVERSION=$ver" "-DNUMERIC=${ver%%[-+]*}.0" "-DOUTFILE=$work/keyrx-out.exe")
if [ -n "$settings" ]; then
    cp "$settings" "$work/"
    options+=("-DPROFILE=$work/$(basename "$settings")")
fi
in_tools "$work" -- makensis "${options[@]}" "$work/installer.nsi" >&2
mv "$work/keyrx-out.exe" "$out"
