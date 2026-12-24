#!/usr/bin/env bash
# Sourced by package.sh: ver, payload, work, DIST_DIR and SOURCE_DATE_EPOCH are set.
# shellcheck disable=SC2154

name=keyrx-$ver-linux-x86_64
mkdir -p "$work/tar"
cp -a "$payload" "$work/tar/$name"
tar -C "$work/tar" --sort=name --mtime="@$SOURCE_DATE_EPOCH" --owner=0 --group=0 \
    --numeric-owner --format=gnu -cf - "$name" | gzip -9n >"$DIST_DIR/$name.tar.gz"

root=$work/deb
doc=$root/usr/share/doc/keyrx
mkdir -p "$root/DEBIAN" "$root/usr/bin" "$doc"
while read -r _ program; do
    cp "$payload/$program" "$root/usr/bin/"
done < <(products)
cp -a "$payload"/{LICENSE,SOURCE,THIRD-PARTY-LICENSES,RUST-STD-COPYRIGHT.html,examples} "$doc/"
{
    echo "keyrx is Copyright (c) the keyrx contributors."
    echo "License: AGPL-3.0-or-later. The full text follows; see also SOURCE."
    echo
    cat "$payload/LICENSE"
} >"$doc/copyright"
printf 'keyrx (%s) unstable; urgency=medium\n\n  * See the release notes.\n\n -- keyrx contributors <noreply@keyrx.invalid>  %s\n' \
    "$ver" "$(date -u -R -d "@$SOURCE_DATE_EPOCH")" | gzip -9n >"$doc/changelog.gz"

# The newest glibc symbol any program asks for, so apt refuses older systems.
glibc=$(for f in "$root"/usr/bin/*; do objdump -T "$f"; done |
    grep -o 'GLIBC_[0-9.]*' | sed 's/GLIBC_//' | sort -uV | tail -1)
[ -n "$glibc" ] || die "cannot read the glibc version of the programs"
[ "$(printf '%s\n%s\n' "$glibc" "$GLIBC_MAX" | sort -V | tail -1)" = "$GLIBC_MAX" ] ||
    die "the programs need glibc $glibc, newer than the allowed $GLIBC_MAX (versions.env)"
cat >"$root/DEBIAN/control" <<CONTROL
Package: keyrx
Version: $ver
Architecture: amd64
Maintainer: keyrx contributors <noreply@keyrx.invalid>
Installed-Size: $(du -sk --apparent-size "$root/usr" | cut -f1)
Depends: libc6 (>= $glibc), libgcc-s1
Section: utils
Priority: optional
Homepage: $(sed -n 's/^homepage = "\(.*\)"$/\1/p' "$REPO/Cargo.toml" | head -1)
Description: keyboard remapper with layers and tap-hold
 keyrx changes what keys do: layers, tap or hold, rules per keyboard.
CONTROL
(cd "$root" && find usr -type f -print0 | sort -z | xargs -0 md5sum) >"$root/DEBIAN/md5sums"
find "$root" -type d -exec chmod 755 {} +
find "$root/usr/share" "$root/DEBIAN" -type f -exec chmod 644 {} +
find "$root" -exec touch -h -d "@$SOURCE_DATE_EPOCH" {} +
dpkg-deb --root-owner-group -Zxz --build "$root" "$DIST_DIR/keyrx_${ver}_amd64.deb" >/dev/null
echo "linux packages: $DIST_DIR (needs glibc >= $glibc)"
