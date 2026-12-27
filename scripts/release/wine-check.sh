#!/usr/bin/env bash
# Usage: wine-check.sh   (after all.sh)
# Installs the Windows installer silently under Wine in a throwaway container,
# runs the programs, uninstalls, and lists what is left. Wine is not Windows:
# a pass here says nothing about SmartScreen, antivirus or real dialogs.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
need docker "Wine runs in a container"

setup=$DIST_DIR/keyrx-$(version)-windows-x86_64-setup.exe
[ -f "$setup" ] || die "no $setup"
tag=keyrx-release-wine:$(sha256sum "$RELEASE_DIR/wine.Dockerfile" | cut -c1-12)
docker image inspect "$tag" >/dev/null 2>&1 ||
    docker build -q -t "$tag" - <"$RELEASE_DIR/wine.Dockerfile" >&2
programs=$(product_lines windows | awk '{print $2}' | tr '\n' ' ')

docker run --rm -i --network none -e PROGRAMS="$programs" -e VERSION="$(version)" \
    -e WINEDEBUG=-all -v "$setup:/setup.exe:ro" "$tag" bash -eu <<'INSIDE'
wineboot -i >/dev/null 2>&1; wineserver -w
users=/root/.wine/drive_c/users/root
dir=$users/AppData/Local/Programs/keyrx
mkdir -p $users/AppData/Roaming/keyrx
echo settings >$users/AppData/Roaming/keyrx/profile.toml
key='HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\keyrx'

install() { wine /setup.exe /S </dev/null; wineserver -w; }
install
install # over itself, as an upgrade does
(cd $dir && find . -type f | sort)
wine reg query "$key" /v DisplayVersion </dev/null | grep -F "$VERSION"
for p in $PROGRAMS; do
    wine "$dir/$p.exe" --help </dev/null >/tmp/help || { echo "FAIL: $p --help"; exit 1; }
    grep -qi usage /tmp/help
    echo "started under Wine: $p.exe"
done
echo "the user's own file" >$dir/mine.txt
# On a busy computer uninstall.exe ends late. Here somebody holds it for 3 s.
wine cmd /c "ping -n 4 127.0.0.1 >nul <$(winepath -w $dir/uninstall.exe)" </dev/null &
sleep 1
wine $dir/uninstall.exe /S </dev/null
# The uninstaller copies itself away and goes on after it has returned.
wait; sleep 5; wineserver -w
left=$(cd $dir && find . -mindepth 1 | sort)
[ "$left" = ./mine.txt ] || { echo "FAIL: left in the folder: $left"; exit 1; }
! wine reg query "$key" </dev/null >/dev/null 2>&1 || { echo "FAIL: uninstall entry left"; exit 1; }
grep -q settings $users/AppData/Roaming/keyrx/profile.toml
echo "uninstalled: only the user's own files are left"
INSIDE
