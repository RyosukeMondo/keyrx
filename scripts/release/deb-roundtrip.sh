#!/usr/bin/env bash
# Usage: deb-roundtrip.sh [IMAGE]   (default: debian:bookworm-slim)
# Installs the .deb with apt in a throwaway container, runs the programs, purges
# it, and requires that only the user's own files are left over.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
need docker "the round trip runs in a container"

image=${1:-debian:bookworm-slim}
deb=$DIST_DIR/keyrx_$(version)_amd64.deb
[ -f "$deb" ] || die "no $deb"
programs=$(products | awk '{print $2}' | tr '\n' ' ')

docker run --rm -i -e PROGRAMS="$programs" -v "$deb:/keyrx.deb:ro" "$image" sh -eu <<'INSIDE'
# Everything on the system, but what changes by itself.
list() {
    find / -xdev \( -path /proc -o -path /sys -o -path /dev -o -path /tmp -o -path /run \
        -o -path /var/lib/dpkg -o -path /var/lib/apt -o -path /var/cache -o -path /var/log \
        -o -path /etc/ld.so.cache \) -prune -o -print | sort
}
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
# The dependencies first, so that only keyrx's own files differ afterwards.
apt-get install -y -qq libgcc-s1 >/dev/null
mkdir -p /root/.config/keyrx
echo "the user's settings" >/root/.config/keyrx/profile.toml
list >/tmp/before
apt-get install -y -qq /keyrx.deb >/dev/null
dpkg -s keyrx | grep -E '^(Version|Depends)'
for p in $PROGRAMS; do "$p" --help >/dev/null; echo "installed and started: $(command -v "$p")"; done
apt-get purge -y -qq keyrx >/dev/null
list >/tmp/after
if ! diff /tmp/before /tmp/after; then echo "FAIL: left over (or removed) files"; exit 1; fi
grep -q settings /root/.config/keyrx/profile.toml
echo "purged: nothing left over, the user's settings are still there"
INSIDE
