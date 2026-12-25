#!/usr/bin/env bash
# Usage: ci-uinput.sh
# Runs scripts/uinput-tests.sh on a GitHub runner. Whether the hosted runners
# can make uinput devices is not verified, so the job may fail without harm.
# Only runs there: it uses sudo to open /dev/uinput.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

[ "${GITHUB_ACTIONS:-}" = true ] || die "for CI only; here run scripts/uinput-tests.sh"
if [ ! -x "$REPO/scripts/uinput-tests.sh" ]; then
    echo "::notice::scripts/uinput-tests.sh is not there yet; nothing tested"
    exit 0
fi
cd "$REPO"
cargo fetch --locked # the tests build offline
docker pull -q python:3.13-slim
sudo modprobe uinput
sudo chmod a+rw /dev/uinput
"$REPO/scripts/uinput-tests.sh"
