#!/usr/bin/env bash
# Sourced by package.sh: ver, payloads, work, DIST_DIR and SOURCE_DATE_EPOCH are
# set. One .tar.gz and one .deb (keyrx-BUNDLE) for each bundle.
# shellcheck disable=SC2154
# shellcheck source=package-deb.sh
source "$RELEASE_DIR/package-deb.sh"

for bundle in $(bundles linux); do
    name=keyrx-$bundle-$ver-linux-x86_64
    mkdir -p "$work/tar/$bundle"
    cp -a "$payloads/$bundle" "$work/tar/$bundle/$name"
    tar -C "$work/tar/$bundle" --sort=name --mtime="@$SOURCE_DATE_EPOCH" --owner=0 --group=0 \
        --numeric-owner --format=gnu -cf - "$name" | gzip -9n >"$DIST_DIR/$name.tar.gz"
    build_deb "$bundle"
done
echo "linux packages: $DIST_DIR"
