#!/usr/bin/env bash
# Usage: deb-roundtrip.sh [IMAGE...]   (default: ubuntu:22.04 debian:stable-slim)
# In throwaway containers: installs both .deb files with apt, checks that nothing
# was enabled, verifies the unit, upgrades, removes, purges, and compares the
# whole system with what it was. Once on a clean system and once beside a set-up
# of the old keyrx_daemon, which must stay as it was.
# KEYRX_LAST=FOLDER  also both, beginning with the packages in FOLDER (those
#                    built before) and upgrading to the new ones.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
need docker "the round trip runs in a container"

images=("$@")
[ ${#images[@]} -gt 0 ] || images=(ubuntu:22.04 debian:stable-slim)
ver=$(version)
for bundle in service app; do
    [ -f "$DIST_DIR/keyrx-${bundle}_${ver}_amd64.deb" ] || die "no keyrx-$bundle .deb in $DIST_DIR"
done

froms=(0)
last=()
if [ -n "${KEYRX_LAST:-}" ]; then
    froms+=(1)
    last=(-v "$(realpath "$KEYRX_LAST"):/last:ro")
fi
for image in "${images[@]}"; do
    for from in "${froms[@]}"; do
        for old in 0 1; do
            echo "=== $image, $([ $old = 1 ] && echo beside the old keyrx_daemon || echo clean)$(
                [ "$from" = 0 ] || echo ", upgraded from the packages before")"
            docker run --rm -i -e VERSION="$ver" -e OLD="$old" -e FROM_LAST="$from" \
                -v "$DIST_DIR:/dist:ro" "${last[@]}" \
                -v "$RELEASE_DIR/roundtrip:/scripts:ro" -v "$REPO/keyrx_daemon:/old:ro" \
                "$image" sh /scripts/inside.sh
        done
    done
done
