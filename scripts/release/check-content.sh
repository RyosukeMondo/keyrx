#!/usr/bin/env bash
# Sourced by check.sh: the checks of what is inside the files.
# shellcheck disable=SC2154  # dir, ver, tmp, commits come from check.sh

# The files a complete release of the systems present in DIR consists of.
expected_files() {
    local d=$1 v=$2 any='' bundle
    if compgen -G "$d/*linux*" >/dev/null || compgen -G "$d/*.deb" >/dev/null; then
        for bundle in $(bundles linux); do
            printf '%s\n' "keyrx-$bundle-$v-linux-x86_64.tar.gz" "keyrx-${bundle}_${v}_amd64.deb" \
                "keyrx-$bundle-$v-linux-x86_64.cdx.json"
        done
        any=1
    fi
    if compgen -G "$d/*windows*" >/dev/null; then
        printf '%s\n' "keyrx-$v-windows-x86_64-setup.exe" "keyrx-$v-windows-x86_64.zip" \
            "keyrx-$v-windows-x86_64.cdx.json"
        any=1
    fi
    [ -z "$any" ] || echo "keyrx-$v-source.tar.gz"
}

system_of() { case $1 in *windows*) echo windows ;; *) echo linux ;; esac; }
# Windows has only the service bundle, and its file names name none.
bundle_of() { case $1 in keyrx-app[-_]*) echo app ;; *) echo service ;; esac; }

# folder_of PACKAGE: where its LICENSE and friends are.
folder_of() {
    local u=$tmp/$1
    case $1 in
        *.tar.gz) echo "$u/${1%.tar.gz}" ;;
        *.deb) echo "$u/root/usr/share/doc/keyrx-$(bundle_of "$1")" ;;
        *.zip) echo "$u/keyrx-$ver-windows-x86_64" ;;
        *.exe) echo "$u" ;; # 7z puts the installer's files at the top
    esac
}

# program_in PACKAGE PROGRAM: the path of a program inside the unpacked file.
program_in() {
    local folder
    folder=$(folder_of "$1")
    case $1 in
        *.deb)
            echo "$tmp/$1/root/usr/bin/$2"
            ;;
        *) echo "$folder/$2$(exe_suffix "$(system_of "$1")")" ;;
    esac
}

check_texts() { # name folder
    local file sha
    for file in LICENSE THIRD-PARTY-LICENSES SOURCE RUST-STD-COPYRIGHT.html; do
        [ -s "$2/$file" ] || fail "$1: no $file"
    done
    cmp -s "$REPO/LICENSE" "$2/LICENSE" || fail "$1: LICENSE is not the repository's"
    head -1 "$2/SOURCE" 2>/dev/null | grep -qF "keyrx $ver " ||
        fail "$1: SOURCE names another version than $ver"
    sha=$(sed -n 's/^  commit:  //p' "$2/SOURCE" 2>/dev/null)
    [ -n "$sha" ] || fail "$1: SOURCE names no commit"
    echo "$sha" >>"$commits"
}

check_package() {
    local name=$1 folder os bundle program file
    os=$(system_of "$name")
    bundle=$(bundle_of "$name")
    folder=$(folder_of "$name")
    check_texts "$name" "$folder"
    while read -r _ program _; do
        file=$(program_in "$name" "$program")
        [ -s "$file" ] || { fail "$name: no program $program"; continue; }
        grep -qF "$program contains" "$folder/THIRD-PARTY-LICENSES" 2>/dev/null ||
            fail "$name: the licence list says nothing about $program"
        check_program "$name" "$os" "$bundle" "$file"
    done < <(product_lines "$os" "$bundle")

    case $bundle in
        service)
            compgen -G "$folder/examples/*.rhai" >/dev/null || fail "$name: no examples"
            [ "$os" != linux ] || check_service_files "$name" "$folder"
            ;;
        app) check_app_files "$name" "$folder" ;;
    esac
    if [[ $name == *.deb ]]; then
        grep -qx "Version: $ver" "$tmp/$name/control/control" ||
            fail "$name: the package's version is not $ver"
        check_maintainer_scripts "$name"
    fi
}

check_readmes() { # name folder
    [ -s "$2/README.md" ] && [ -s "$2/README.ja.md" ] || fail "$1: no README in English and Japanese"
}

check_service_files() { # name folder
    local name=$1 folder=$2 system=$REPO/next/os-linux/system root=$tmp/$1/root unit f
    check_readmes "$name" "$folder"
    if [[ $name == *.tar.gz ]]; then
        for f in "$system"/*; do
            cmp -s "$f" "$folder/system/${f##*/}" || fail "$name: system/${f##*/} is not the repository's"
        done
        return
    fi
    unit=$root/usr/lib/systemd/system/keyrx@.service
    grep -q '^ExecStart=/usr/bin/keyrx run ' "$unit" 2>/dev/null ||
        fail "$name: no unit that starts /usr/bin/keyrx"
    cmp -s "$system/70-keyrx.rules" "$root/usr/lib/udev/rules.d/70-keyrx.rules" ||
        fail "$name: the udev rule is missing or another"
    cmp -s "$system/keyrx.sysusers" "$root/usr/lib/sysusers.d/keyrx.conf" ||
        fail "$name: the sysusers file is missing or another"
    for f in keyrx-setup:bin/keyrx-setup first-layout:share/keyrx/first-layout \
        org.keyrx.setup.policy:share/polkit-1/actions/org.keyrx.setup.policy \
        keyrx-polkit.rules:share/polkit-1/rules.d/60-keyrx.rules \
        org.keyrx.settings.desktop:share/applications/org.keyrx.settings.desktop; do
        cmp -s "$system/${f%%:*}" "$root/usr/${f#*:}" || fail "$name: usr/${f#*:} is missing or another"
    done
    cmp -s "$system/keyrx-tray.desktop" "$root/etc/xdg/autostart/keyrx-tray.desktop" ||
        fail "$name: the sign does not start with the desktop"
    [ -x "$root/usr/bin/keyrx-setup" ] || fail "$name: keyrx-setup is not a program"
    [ -s "$root/usr/share/icons/hicolor/scalable/apps/org.keyrx.settings.svg" ] || fail "$name: no icon"
    grep -q '^  npm react ' "$folder/THIRD-PARTY-LICENSES" 2>/dev/null ||
        fail "$name: the licence list does not name the npm packages"
    for f in etc/xdg/autostart usr/share/applications; do
        cmp -s "$system/keyrx-apps.desktop" <(grep -v '^TryExec=' "$root/$f/keyrx-apps.desktop" 2>/dev/null) ||
            fail "$name: $f/keyrx-apps.desktop is missing or another"
    done
    for f in keyrx-apps keyrx-tray; do
        grep -qx "/etc/xdg/autostart/$f.desktop" "$tmp/$name/control/conffiles" 2>/dev/null ||
            fail "$name: the autostart file $f.desktop is not a conffile"
    done
}

check_app_files() { # name folder
    local name=$1 folder=$2 f
    check_readmes "$name" "$folder"
    grep -q '^  npm react ' "$folder/THIRD-PARTY-LICENSES" 2>/dev/null ||
        fail "$name: the licence list does not name the npm packages"
    if [[ $name == *.deb ]]; then
        for f in usr/bin/keyrx-app usr/share/applications/org.keyrx.app.desktop \
            usr/share/metainfo/org.keyrx.app.metainfo.xml \
            usr/share/icons/hicolor/scalable/apps/org.keyrx.app.svg; do
            [ -s "$tmp/$name/root/$f" ] || fail "$name: no $f"
        done
        grep -q '^Depends: keyrx-service (= ' "$tmp/$name/control/control" ||
            fail "$name: does not depend on keyrx-service"
    fi
}

# Installing must never start remapping: no script enables or starts anything.
check_maintainer_scripts() { # name
    local found
    found=$(grep -rnE 'systemctl[^#]*[[:space:]](enable|start|restart|try-restart|reload-or-restart)([[:space:]]|$)|--now' \
        "$tmp/$1/control" 2>/dev/null | grep -v '^[^:]*:[0-9]*:[[:space:]]*\(#\|echo\)' || true)
    [ -z "$found" ] || fail "$1: a maintainer script starts or enables the service: $found"
    [ ! -e "$tmp/$1/root/etc/systemd" ] || fail "$1: installs files into /etc/systemd"
}

# Our driver for tests of Windows must never reach a user: no driver, catalog or
# certificate file, and no program of the kind Windows loads as a driver.
check_no_driver() {
    local found
    found=$(find "$tmp" -type f \( -iname '*.sys' -o -iname '*.inf' -o -iname '*.cat' \
        -o -iname '*.cer' -o -iname '*.pfx' -o -iname '*.pvk' -o -iname 'keyrxmark*' \) -printf '%P\n')
    [ -z "$found" ] || fail "driver or certificate files inside: $found"
    found=$(find "$tmp" -type f -print0 | python3 -I "$RELEASE_DIR/find_drivers.py") ||
        fail "cannot look for drivers"
    [ -z "$found" ] || fail "a Windows driver inside: ${found//$tmp\//}"
}

check_program() {
    local name=$1 os=$2 bundle=$3 file=$4 out glibc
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
    if [ "$bundle" = app ]; then
        note "$name: the window is not started here (app-smoke.sh does)"
        return
    fi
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
