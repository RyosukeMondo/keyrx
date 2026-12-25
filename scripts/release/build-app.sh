#!/usr/bin/env bash
# Usage: build-app.sh linux|windows
# The window (next/app): its pages and engine (WebAssembly), then the program,
# all in the build image. build.sh calls it for Linux. For Windows it is a step
# of its own: no app is in the Windows packages yet.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
# shellcheck source=container.sh
source "$RELEASE_DIR/container.sh"

[ $# -eq 1 ] || die "usage: build-app.sh linux|windows"
os=$1
triple=$(target_triple "$os")
[ -d "$REPO/$APP_DIR" ] || die "there is no $APP_DIR"
mkdir -p "$STAGE_DIR/$os"
sync_source
in_build bash /build/src/scripts/release/inside.sh app "$triple" "/build/stage/$os"
