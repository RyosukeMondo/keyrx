#!/usr/bin/env bash
# Usage: check.sh DIR
# Verifies a folder of finished files: checksums, one version and one commit,
# licence files, nothing private inside, programs start. Windows programs are
# not run here. Every problem is reported; exit 1 if there is any.
# KEYRX_ALLOW_DIRTY=1 accepts files made from uncommitted changes.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
# shellcheck source=tools.sh
source "$RELEASE_DIR/tools.sh"
# shellcheck source=check-content.sh
source "$RELEASE_DIR/check-content.sh"

[ $# -eq 1 ] || die "usage: check.sh DIR"
[ -d "$1" ] || die "no folder '$1'"
dir=$(cd "$1" && pwd)
ver=$(version)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
problems=0
fail() { echo "FAIL: $*"; problems=$((problems + 1)); }
note() { echo "note: $*"; }

check_checksums() {
    [ -f "$dir/SHA256SUMS" ] || { fail "no SHA256SUMS"; return; }
    (cd "$dir" && sha256sum --quiet --strict -c SHA256SUMS) || fail "a checksum differs"
    local listed present
    listed=$(sed 's/^[0-9a-f]*  //' "$dir/SHA256SUMS" | LC_ALL=C sort)
    present=$(find "$dir" -mindepth 1 -printf '%P\n' | grep -vx SHA256SUMS | LC_ALL=C sort)
    [ "$listed" = "$present" ] || fail "SHA256SUMS does not list exactly the files of the folder"
}

# unpack FILE: into $tmp/<package file name>/
unpack() {
    local file=$1 into
    into=$tmp/$(basename "$file")
    mkdir -p "$into"
    case $file in
        *.tar.gz) tar -xzf "$file" -C "$into" ;;
        *.deb) dpkg-deb -x "$file" "$into/root" && dpkg-deb -e "$file" "$into/control" ;;
        *.zip) python3 -I -m zipfile -e "$file" "$into" >/dev/null ;;
        *.exe) in_tools "$dir" "$into" -- 7z x -y -o"$into" "$file" >/dev/null ;;
    esac || fail "cannot unpack $(basename "$file")"
}

# folder_of PACKAGE: where its LICENSE and friends are.
folder_of() {
    local u=$tmp/$1
    case $1 in
        *.tar.gz) echo "$u/keyrx-$ver-linux-x86_64" ;;
        *.deb) echo "$u/root/usr/share/doc/keyrx" ;;
        *.zip) echo "$u/keyrx-$ver-windows-x86_64" ;;
        *.exe) echo "$u" ;; # 7z puts the installer's files at the top
    esac
}

check_checksums
mapfile -t expected < <(expected_files "$dir" "$ver")
[ ${#expected[@]} -gt 0 ] || fail "no packages in $dir"
for name in "${expected[@]}"; do
    [ -f "$dir/$name" ] || fail "missing $name"
done
while read -r name; do
    printf '%s\n' "${expected[@]}" SHA256SUMS | grep -qxF "$name" ||
        fail "unexpected file $name (another version?)"
done < <(find "$dir" -mindepth 1 -printf '%P\n')

commits=$tmp/commits
: >"$commits"
for name in "${expected[@]}"; do
    case $name in
        *-source.tar.gz | *.cdx.json) continue ;;
    esac
    [ -f "$dir/$name" ] || continue
    unpack "$dir/$name"
    check_package "$name"
done
check_sboms
check_one_commit
check_private

if [ $problems -gt 0 ]; then
    echo "check: $problems problem(s) in $dir"
    exit 1
fi
echo "check: ok, keyrx $ver, ${#expected[@]} files"
