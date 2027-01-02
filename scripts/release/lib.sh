#!/usr/bin/env bash
# Shared by the release scripts: paths, product list, version, commit.
# shellcheck disable=SC2034  # the variables are read by the scripts that source this
set -euo pipefail

RELEASE_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
REPO=$(cd "$RELEASE_DIR/../.." && pwd)
BUILD_DIR=${KEYRX_BUILD_DIR:-$REPO/target/release-build}
STAGE_DIR=$BUILD_DIR/stage
DIST_DIR=${KEYRX_DIST:-$REPO/target/dist}
JOBS=${KEYRX_JOBS:-5}
LINUX_TARGET=x86_64-unknown-linux-gnu
WINDOWS_TARGET=x86_64-pc-windows-msvc
# shellcheck source=versions.env
source "$RELEASE_DIR/versions.env"

die() { echo "error: $*" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || die "'$1' is not installed ($2)"; }

APP_DIR=next/app

# product_lines [SYSTEM] [BUNDLE]: lines of "package program systems bundle [view]".
product_lines() {
    awk -v os="${1:-}" -v bundle="${2:-}" '
        /^[[:space:]]*(#|$)/ { next }
        (os == "" || index("," $3 ",", "," os ",")) && (bundle == "" || $4 == bundle)
    ' "${KEYRX_PRODUCTS:-$RELEASE_DIR/products}"
}

# The bundles that exist for a system, one per line.
bundles() { product_lines "$1" | awk '!seen[$4]++ { print $4 }'; }

target_triple() {
    case $1 in
        linux) echo "$LINUX_TARGET" ;;
        windows) echo "$WINDOWS_TARGET" ;;
        *) die "unknown target '$1' (linux or windows)" ;;
    esac
}

exe_suffix() { if [ "$1" = windows ]; then echo .exe; fi; }

# The version of the release, from Cargo.toml and nowhere else.
version() {
    local names
    names=$(product_lines '' service | awk '{print $1}' | tr '\n' ' ')
    (cd "$REPO" && cargo metadata --format-version 1 --no-deps --locked) |
        python3 -I "$RELEASE_DIR/version.py" "$names"
}

# The commit the files are made from; "-dirty" if the tree differs from it.
commit() {
    local sha
    sha=$(git -C "$REPO" rev-parse HEAD)
    if [ -n "$(git -C "$REPO" status --porcelain)" ]; then sha=$sha-dirty; fi
    echo "$sha"
}

source_date_epoch() { git -C "$REPO" log -1 --format=%ct; }

# The signing hook. Nothing is signed unless KEYRX_SIGN_CMD names a command that
# signs the file given to it, in place. No certificate exists today.
sign_if_configured() {
    if [ -n "${KEYRX_SIGN_CMD:-}" ]; then "$KEYRX_SIGN_CMD" "$1" || die "signing $1 failed"; fi
}
