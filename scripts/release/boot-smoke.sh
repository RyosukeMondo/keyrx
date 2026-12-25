#!/usr/bin/env bash
# Usage: boot-smoke.sh [BASE-IMAGE...]   (default: ubuntu:22.04 debian:stable-slim)
# Installs the service .deb in a container that booted systemd and starts
# keyrx@alice on a pretend keyboard, which this computer makes for the time of
# the test (no key is pressed on it). The container gets /dev/uinput and that
# one keyboard, no other device; it is not privileged and has no network.
# It changes nothing of this computer's own units, udev or groups.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
need docker "systemd boots in a container"
[ -e /dev/uinput ] || die "there is no /dev/uinput"

bases=("$@")
[ ${#bases[@]} -gt 0 ] || bases=(ubuntu:22.04 debian:stable-slim)
ver=$(version)
[ -f "$DIST_DIR/keyrx-service_${ver}_amd64.deb" ] || die "no keyrx-service .deb in $DIST_DIR"

keyboard='' system=''
away() {
    for id in $system $keyboard; do docker rm -f "$id" >/dev/null 2>&1 || true; done
    system='' keyboard=''
}
trap away EXIT

for base in "${bases[@]}"; do
    echo "=== systemd booted, $base"
    tag=keyrx-boot:$( (echo "$base"; cat "$RELEASE_DIR/boot/Dockerfile") | sha256sum | cut -c1-12)
    docker image inspect "$tag" >/dev/null 2>&1 ||
        docker build -q --build-arg "BASE=$base" -t "$tag" - <"$RELEASE_DIR/boot/Dockerfile" >&2
    # Not beginning with "keyrx": those are outputs of keyrx, which it never takes.
    name="boot-smoke-keyboard-$$-$RANDOM$RANDOM"
    keyboard=$(docker run -d --network none --device /dev/uinput -v "$RELEASE_DIR/boot:/boot-smoke:ro" \
        "$tag" timeout 600 python3 -I /boot-smoke/pretend.py "$name")
    node=''
    for _ in $(seq 100); do
        node=$(docker logs "$keyboard" 2>/dev/null)
        [ -z "$node" ] || break
        sleep 0.1
    done
    # Only a device with the name just made up may go into the container.
    [ -n "$node" ] && [ "$(cat "/sys/class/input/${node##*/}/device/name")" = "$name" ] ||
        { docker logs "$keyboard"; die "no pretend keyboard"; }
    system=$(docker run -d --network none --cgroupns private --tmpfs /run --tmpfs /run/lock \
        --security-opt writable-cgroups=true --security-opt seccomp=unconfined \
        --security-opt apparmor=unconfined --cap-add SYS_ADMIN --cap-add SYS_NICE --cap-add NET_ADMIN \
        --ulimit memlock=-1:-1 --device /dev/uinput --device "$node" \
        -v "$DIST_DIR:/dist:ro" -v "$RELEASE_DIR/boot:/boot-smoke:ro" "$tag")
    state=''
    for _ in $(seq 150); do
        state=$(docker exec "$system" systemctl is-system-running 2>/dev/null || true)
        case $state in running | degraded) break ;; esac
        sleep 0.2
    done
    case $state in
        running | degraded) echo "booted: $state" ;;
        *) docker logs "$system" | tail -20; die "systemd did not boot ($state)" ;;
    esac
    timeout 300 docker exec -e VERSION="$ver" -e NODE="$node" -e NAME="$name" "$system" \
        sh /boot-smoke/inside.sh
    away
done
