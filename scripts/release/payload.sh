#!/usr/bin/env bash
# Usage: payload.sh linux|windows   (after build.sh)
# One folder per bundle, from which every package of it is made: programs,
# LICENSE, the licence list, where the source is, and what the bundle needs
# besides. The SBOMs go to dist.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

[ $# -eq 1 ] || die "usage: payload.sh linux|windows"
os=$1
triple=$(target_triple "$os")
ver=$(version)
sha=$(commit)
url=$(sed -n 's/^repository = "\(.*\)"$/\1/p' "$REPO/Cargo.toml" | head -1)
[ -n "$url" ] || die "Cargo.toml names no repository"
mkdir -p "$DIST_DIR"

# The second licences that folders of the repository also have (own-licences).
second_licences() {
    local folder text spdx
    while read -r folder text spdx; do
        printf '\n%s may be used under %s (%s/%s in the source).\n' \
            "$folder" "${spdx% OR *}" "$folder" "$text"
    done < <(grep -Ev '^[[:space:]]*(#|$)' "$RELEASE_DIR/own-licences")
}

write_source() {
    cat <<TEXT
keyrx $ver is free software: GNU AGPL version 3 or later (file LICENSE).

The source of exactly this version:
  commit:  $sha
  online:  $url/tree/${sha%-dirty}
  archive: keyrx-$ver-source.tar.gz, offered in the same place as this package
TEXT
    second_licences
}

copy_examples() {
    local glob f found
    mkdir -p "$1/examples"
    while read -r glob; do
        found=0
        for f in "$REPO"/$glob; do
            [ -f "$f" ] || continue
            cp "$f" "$1/examples/"
            found=1
        done
        [ $found = 1 ] || die "no file matches '$glob' (shipped-examples)"
    done < <(grep -Ev '^[[:space:]]*(#|$)' "$RELEASE_DIR/shipped-examples")
}

notices() { # bundle out
    local bundle=$1 out=$2 extra=() args=() package program pages sbom
    while read -r package program _ _ pages; do args+=("$package:$program${pages:+:$pages}"); done \
        < <(product_lines "$os" "$bundle")
    sbom=keyrx-$bundle-$ver-$os-x86_64.cdx.json
    # Windows has one bundle today, and its files carry no bundle name.
    [ "$os" = linux ] || sbom=keyrx-$ver-$os-x86_64.cdx.json
    if [ "$bundle" = app ]; then
        extra=(--manifest "$REPO/$APP_DIR/src-tauri/Cargo.toml" --web keyrx-web
            --npm "$STAGE_DIR/$os/app-npm.json")
    fi
    [[ "${args[*]} " != *:view\ * ]] || extra+=(--view-npm "$STAGE_DIR/$os/view-npm.json")
    python3 -I "$RELEASE_DIR/notices.py" --repo "$REPO" --target "$triple" \
        --version "$ver" --commit "$sha" --notices "$out/THIRD-PARTY-LICENSES" \
        --sbom "$DIST_DIR/$sbom" "${extra[@]}" "${args[@]}"
}

payload() { # bundle
    local bundle=$1 out=$BUILD_DIR/payload/$os/$1 program file
    rm -rf "$out"
    mkdir -p "$out"
    while read -r _ program _; do
        file=$program$(exe_suffix "$os")
        [ -f "$STAGE_DIR/$os/$file" ] || die "$file is not built; run build.sh $os"
        cp "$STAGE_DIR/$os/$file" "$out/"
        chmod 755 "$out/$file"
    done < <(product_lines "$os" "$bundle")
    cp "$REPO/LICENSE" "$out/LICENSE"
    cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" \
        "$out/RUST-STD-COPYRIGHT.html" || die "the toolchain has no COPYRIGHT-library.html"
    notices "$bundle" "$out"
    write_source >"$out/SOURCE"
    [ "$bundle" != service ] || copy_examples "$out"
    if [ "$os" = linux ]; then
        cp "$RELEASE_DIR"/linux/README.md "$RELEASE_DIR"/linux/README.ja.md "$out/"
        if [ "$bundle" = service ]; then
            cp -r "$REPO/next/os-linux/system" "$out/system"
            cp "$REPO/$APP_DIR/src-tauri/icons/icon.svg" "$out/system/org.keyrx.settings.svg"
        else
            cp "$RELEASE_DIR/linux/org.keyrx.app.desktop" "$out/"
            cp "$REPO/$APP_DIR/src-tauri/icons/icon.svg" "$out/org.keyrx.app.svg"
            cp "$REPO/$APP_DIR/src-tauri/icons/icon.png" "$out/org.keyrx.app.png"
            sed -e "s/@VERSION@/$ver/" -e "s/@DATE@/$(date -u -d "@$(source_date_epoch)" +%F)/" \
                "$RELEASE_DIR/linux/org.keyrx.app.metainfo.xml" >"$out/org.keyrx.app.metainfo.xml"
        fi
    fi
    find "$out" -type f ! -perm -u+x -exec chmod 644 {} +
    find "$out" -exec touch -h -d "@$(source_date_epoch)" {} +
    echo "payload: $out"
}

rm -rf "$BUILD_DIR/payload/$os"
list=$(bundles "$os")
[ -n "$list" ] || die "no product for $os"
for bundle in $list; do payload "$bundle"; done
