#!/usr/bin/env bash
# Usage: app-smoke.sh   (after all.sh)
# Installs both .deb files in a container, starts a pretend service (no keyboard)
# and then the window on a virtual screen, and saves a picture of it to
# $KEYRX_BUILD_DIR/smoke/app.png for a person to look at.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
# shellcheck source=container.sh
source "$RELEASE_DIR/container.sh"
need docker "the window runs in a container"

ver=$(version)
for bundle in service app; do
    [ -f "$DIST_DIR/keyrx-${bundle}_${ver}_amd64.deb" ] || die "no keyrx-$bundle .deb in $DIST_DIR"
done
# The pretend service is a test program of next/app: it needs Node and the built
# engine, which the source copy of the last build has.
[ -d "$SRC_DIR/next/app/src/engine" ] || die "no built engine in $SRC_DIR; run build.sh linux"
out=$BUILD_DIR/smoke
rm -rf "$out"
mkdir -p "$out"
docker run --rm "$(build_image)" tar -C /opt -cf - node | tar -C "$out" -xf -
tag=keyrx-smoke:$(sha256sum "$RELEASE_DIR/smoke/Dockerfile" | cut -c1-12)
docker image inspect "$tag" >/dev/null 2>&1 ||
    docker build -q -t "$tag" - <"$RELEASE_DIR/smoke/Dockerfile" >&2
docker run --rm --init -e VERSION="$ver" -e HOST_UID="$(id -u)" -v "$DIST_DIR:/dist:ro" \
    -v "$out/node:/opt/node:ro" -v "$SRC_DIR:/src:ro" -v "$out:/out" \
    -v "$RELEASE_DIR/smoke:/scripts:ro" "$tag" sh /scripts/inside.sh
echo "picture: $out/app.png"
