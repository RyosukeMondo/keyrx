#!/usr/bin/env bash
# Usage: payload.sh linux|windows   (after build.sh)
# The folder every package of a target is made from: programs, LICENSE, the
# licence list, where the source is, the examples. The SBOM goes to dist.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

[ $# -eq 1 ] || die "usage: payload.sh linux|windows"
os=$1
triple=$(target_triple "$os")
ver=$(version)
sha=$(commit)
out=$BUILD_DIR/payload/$os
rm -rf "$out"
mkdir -p "$out/examples" "$DIST_DIR"

args=()
while read -r package program; do
    file=$program$(exe_suffix "$os")
    [ -f "$STAGE_DIR/$os/$file" ] || die "$file is not built; run build.sh $os"
    cp "$STAGE_DIR/$os/$file" "$out/"
    chmod 755 "$out/$file"
    args+=("$package:$program")
done < <(products)

cp "$REPO/LICENSE" "$out/LICENSE"
cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" "$out/RUST-STD-COPYRIGHT.html" ||
    die "the toolchain has no COPYRIGHT-library.html"
python3 -I "$RELEASE_DIR/notices.py" --repo "$REPO" --target "$triple" \
    --version "$ver" --commit "$sha" --notices "$out/THIRD-PARTY-LICENSES" \
    --sbom "$DIST_DIR/keyrx-$ver-$os-x86_64.cdx.json" "${args[@]}"

url=$(sed -n 's/^repository = "\(.*\)"$/\1/p' "$REPO/Cargo.toml" | head -1)
[ -n "$url" ] || die "Cargo.toml names no repository"
cat > "$out/SOURCE" <<TEXT
keyrx $ver is free software: GNU AGPL version 3 or later (file LICENSE).

The source of exactly this version:
  commit:  $sha
  online:  $url/tree/${sha%-dirty}
  archive: keyrx-$ver-source.tar.gz, offered in the same place as this package
TEXT
while read -r folder text spdx; do
    printf '\nIn the source, %s may also be used under its %s (%s).\n' "$folder" "$text" "$spdx"
done < <(grep -Ev '^[[:space:]]*(#|$)' "$RELEASE_DIR/own-licences") >> "$out/SOURCE"

while read -r glob; do
    found=0
    for f in "$REPO"/$glob; do
        [ -f "$f" ] || continue
        cp "$f" "$out/examples/"
        found=1
    done
    [ $found = 1 ] || die "no file matches '$glob' (shipped-examples)"
done < <(grep -Ev '^[[:space:]]*(#|$)' "$RELEASE_DIR/shipped-examples")

find "$out" -type f ! -perm -u+x -exec chmod 644 {} +
find "$out" -exec touch -h -d "@$(source_date_epoch)" {} +
echo "payload: $out"
