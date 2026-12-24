#!/usr/bin/env bash
# Sourced by check.sh: the checks of what is inside the files.
# shellcheck disable=SC2154  # dir, ver, tmp, commits come from check.sh

# The files a complete release of the systems present in DIR consists of.
expected_files() {
    local d=$1 v=$2 any=
    if compgen -G "$d/*linux*" >/dev/null || compgen -G "$d/*.deb" >/dev/null; then
        printf '%s\n' "keyrx-$v-linux-x86_64.tar.gz" "keyrx_${v}_amd64.deb" \
            "keyrx-$v-linux-x86_64.cdx.json"
        any=1
    fi
    if compgen -G "$d/*windows*" >/dev/null; then
        printf '%s\n' "keyrx-$v-windows-x86_64-setup.exe" "keyrx-$v-windows-x86_64.zip" \
            "keyrx-$v-windows-x86_64.cdx.json"
        any=1
    fi
    [ -z "$any" ] || echo "keyrx-$v-source.tar.gz"
}

check_package() {
    local name=$1 folder os=linux file sha
    case $name in *windows*) os=windows ;; esac
    folder=$(folder_of "$name")
    # 7z puts the installer's files at the top, beside its own plugin folder.
    case $name in *.exe) folder=$tmp/$name ;; esac

    for file in LICENSE THIRD-PARTY-LICENSES SOURCE RUST-STD-COPYRIGHT.html; do
        [ -s "$folder/$file" ] || fail "$name: no $file"
    done
    cmp -s "$REPO/LICENSE" "$folder/LICENSE" || fail "$name: LICENSE is not the repository's"
    compgen -G "$folder/examples/*.rhai" >/dev/null || fail "$name: no examples"
    head -1 "$folder/SOURCE" 2>/dev/null | grep -qF "keyrx $ver " ||
        fail "$name: SOURCE names another version than $ver"
    sha=$(sed -n 's/^  commit:  //p' "$folder/SOURCE" 2>/dev/null)
    [ -n "$sha" ] || fail "$name: SOURCE names no commit"
    echo "$sha" >>"$commits"

    while read -r _ program; do
        if [[ $name == *.deb ]]; then
            file=$tmp/$name/root/usr/bin/$program
        else
            file=$folder/$program$(exe_suffix $os)
        fi
        [ -s "$file" ] || { fail "$name: no program $program"; continue; }
        grep -qF "$program contains" "$folder/THIRD-PARTY-LICENSES" 2>/dev/null ||
            fail "$name: the licence list says nothing about $program"
        check_program "$name" "$os" "$file"
    done < <(products)

    if [[ $name == *.deb ]]; then
        grep -qx "Version: $ver" "$tmp/$name/control/control" ||
            fail "$name: the package's version is not $ver"
    fi
}

check_program() {
    local name=$1 os=$2 file=$3 out glibc
    if [ "$os" = windows ]; then
        if command -v objdump >/dev/null; then
            ! objdump -p "$file" | grep -qi 'DLL Name: vcruntime' ||
                fail "$name: needs the Visual C++ runtime on the user's machine"
        fi
        note "$name: Windows programs are not run here"
        return
    fi
    glibc=$(objdump -T "$file" | grep -o 'GLIBC_[0-9.]*' | sed 's/GLIBC_//' | sort -uV | tail -1)
    [ "$(printf '%s\n%s\n' "$glibc" "$GLIBC_MAX" | sort -V | tail -1)" = "$GLIBC_MAX" ] ||
        fail "$name: $(basename "$file") needs glibc $glibc > $GLIBC_MAX"
    timeout 10 "$file" --help >/dev/null 2>&1 || fail "$name: $(basename "$file") --help fails"
    if out=$(timeout 10 "$file" --version 2>&1); then
        grep -qwF "$ver" <<<"$out" || fail "$name: --version says '$out', not $ver"
    else
        note "$name: $(basename "$file") has no --version"
    fi
}

check_sboms() {
    local f
    for f in "$dir"/*.cdx.json; do
        [ -f "$f" ] || continue
        python3 -I - "$f" "$ver" >>"$commits" <<'PY' || fail "$(basename "$f"): wrong version or unreadable"
import json, sys
bom = json.load(open(sys.argv[1]))
if bom["metadata"]["component"]["version"] != sys.argv[2]:
    sys.exit(1)
print(next(p["value"] for p in bom["metadata"]["properties"] if p["name"] == "keyrx:commit"))
PY
    done
}

check_one_commit() {
    local all
    all=$(sort -u "$commits")
    [ "$(wc -l <<<"$all")" -le 1 ] || fail "files were made from different commits: $all"
    if [[ $all == *-dirty* && ${KEYRX_ALLOW_DIRTY:-} != 1 ]]; then
        fail "made from uncommitted changes; the source cannot be offered"
    fi
}

# No home folder, user or machine name of whoever built it. The source archive
# is the public repository and is not searched.
# The last pattern ends in two backslashes: one, as grep reads it.
# shellcheck disable=SC1003
check_private() {
    local patterns=(-e '/home/[A-Za-z0-9._-]+' -e '/Users/[A-Za-z0-9._-]+'
        -e '[A-Za-z]:\\Users\\') word found
    for word in "$(id -un)" "$(uname -n)"; do
        # Too common to mean anything: CI's "runner", "root", short names.
        case $word in root | runner | localhost) continue ;; esac
        [ ${#word} -ge 4 ] && patterns+=(-e "$word")
    done
    [ ${#HOME} -ge 6 ] && patterns+=(-e "$HOME")
    for word in ${KEYRX_PRIVATE_WORDS:-}; do patterns+=(-e "$word"); done
    # -a: programs are searched like text.
    found=$(grep -raoiE "${patterns[@]}" "$tmp" --exclude=commits | sort -u | head -10 || true)
    [ -z "$found" ] || fail "private paths or names inside:
${found//$tmp\//  }"
}
