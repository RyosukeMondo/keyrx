#!/usr/bin/env bash
# Usage: package.sh linux|windows   (after build.sh)
# Linux: .tar.gz and .deb. Windows: per-user installer (NSIS) and .zip.
# Everything goes to $KEYRX_DIST. No root.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
# shellcheck source=tools.sh
source "$RELEASE_DIR/tools.sh"

[ $# -eq 1 ] || die "usage: package.sh linux|windows"
os=$1
"$RELEASE_DIR/payload.sh" "$os"
ver=$(version)
payload=$BUILD_DIR/payload/$os
work=$BUILD_DIR/package/$os
SOURCE_DATE_EPOCH=$(source_date_epoch)
export SOURCE_DATE_EPOCH
rm -rf "$work"
mkdir -p "$work" "$DIST_DIR"
# shellcheck source=package-linux.sh
# shellcheck source=package-windows.sh
source "$RELEASE_DIR/package-$os.sh"
