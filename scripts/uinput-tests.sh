#!/usr/bin/env bash
# Runs the tests of keyrx-os-linux that need pretend keyboards.
#
# They need /dev/uinput, which only root has. Root is taken in a container that
# has no network, sees this folder read-only and may use input devices. The
# tests use only devices they made themselves. SYS_PTRACE is there because the
# service hides its files from other programs, and the tests look at them. The
# service may lock all its memory, as in its unit.
#
#   scripts/uinput-tests.sh                    all, debug build
#   scripts/uinput-tests.sh --release latency  one file of tests, release build
#   scripts/uinput-tests.sh in_front           desktops without a screen; the first
#                                              time it builds an image for them
#   scripts/uinput-tests.sh keyrx_os_linux     those inside the library
#   scripts/uinput-tests.sh safety kill        only tests with "kill" in the name
#
# KEYRX_BINARY=FILE          test this `keyrx` (say, the one out of a package)
#                            where the tests start the one cargo built.
# KEYRX_OWNER_CONFIG=FOLDER  also give the tests this folder (read-only).
# THREADS=N                  tests at the same time (4).
# ROUNDS=N SEED=N            of the fuzz (6 rounds, seed 1).
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
plain=python:3.13-slim # any image with glibc
fail() { echo "uinput-tests: $*" >&2; exit 2; }

[ -e /dev/uinput ] || fail "there is no /dev/uinput (sudo modprobe uinput)"
[ -d /dev/input ] || fail "there is no /dev/input"
docker info >/dev/null 2>&1 || fail "docker does not answer"
docker image inspect "$plain" >/dev/null 2>&1 || fail "docker has no image $plain"

profile=()
[ "${1:-}" = --release ] && { profile=(--release); shift; }
only=${1:-}
filter=${2:-}

export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$root/target/next}
cd "$root"
built=$(nice -n 10 cargo test --offline -j 5 "${profile[@]}" -p keyrx-os-linux --no-run --message-format=json) ||
  fail "the tests do not build"
mapfile -t tests < <(python3 -c '
import json, sys
for line in sys.stdin:
    m = json.loads(line)
    if m.get("executable") and (m["target"]["kind"] == ["test"] or m["target"]["name"] == "keyrx_os_linux"):
        print(m["target"]["name"], m["executable"])' <<<"$built" | sort -u)

owner=(-e "SHOW=${SHOW:-}" -e "ROUNDS=${ROUNDS:-}" -e "SEED=${SEED:-}")
if [ -n "${KEYRX_OWNER_CONFIG:-}" ]; then
  owner+=(-v "$KEYRX_OWNER_CONFIG:/owner-config:ro" -e KEYRX_OWNER_CONFIG=/owner-config)
fi
# The tests start the program from where cargo builds it: put the other one there.
if [ -n "${KEYRX_BINARY:-}" ]; then
  [ -x "$KEYRX_BINARY" ] || fail "$KEYRX_BINARY is not a program"
  program_of_cargo=$CARGO_TARGET_DIR/$([ ${#profile[@]} -gt 0 ] && echo release || echo debug)/keyrx
  [ -x "$program_of_cargo" ] || fail "cargo built no $program_of_cargo"
  owner+=(-v "$(realpath "$KEYRX_BINARY"):$program_of_cargo:ro")
  echo "uinput-tests: the program under test is $KEYRX_BINARY"
fi
failed=0 ran=0
for test in "${tests[@]}"; do
  read -r name program <<<"$test"
  [ -z "$only" ] || [ "$only" = "$name" ] || continue
  # Measuring needs the computer for itself: only when asked for by name.
  [ "$name" != latency ] || [ "$only" = latency ] || continue
  # Desktops are in an image of their own, which has to be downloaded once.
  image=$plain
  if [ "$name" = in_front ]; then
    [ "$only" = in_front ] || continue
    image=keyrx-desktops
    docker build -q -t "$image" next/os-linux/tests/desktop >/dev/null || fail "no image with desktops"
  fi
  ran=$((ran + 1))
  echo "== $name"
  # An empty SHOW and filter are no words at all.
  # shellcheck disable=SC2086
  docker run --rm --init --network none --memory 1g --cap-add SYS_PTRACE --ulimit memlock=-1:-1 \
    --device /dev/uinput -v /dev/input:/dev/input --device-cgroup-rule 'c 13:* rmw' \
    -v "$root:$root:ro" -v "$CARGO_TARGET_DIR:$CARGO_TARGET_DIR:ro" -w "$root" "${owner[@]}" \
    "$image" "$program" --ignored --test-threads "${THREADS:-4}" ${SHOW:+--nocapture} $filter || failed=1
done
[ "$ran" -gt 0 ] || fail "no file of tests is called '$only'"
exit "$failed"
