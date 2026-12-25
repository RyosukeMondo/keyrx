#!/usr/bin/env bash
# Usage: package.sh linux|windows   (after build.sh)
# Linux: a .tar.gz and a .deb for each bundle. Windows: per-user installer (NSIS)
# and .zip of the service bundle.
# Everything goes to $KEYRX_DIST. No root.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
# shellcheck source=tools.sh
source "$RELEASE_DIR/tools.sh"

[ $# -eq 1 ] || die "usage: package.sh linux|windows"
os=$1
"$RELEASE_DIR/payload.sh" "$os"
ver=$(version)
payloads=$BUILD_DIR/payload/$os
work=$BUILD_DIR/package/$os
SOURCE_DATE_EPOCH=$(source_date_epoch)
export SOURCE_DATE_EPOCH
rm -rf "$work"
mkdir -p "$work" "$DIST_DIR"
[ "$os" != windows ] || [ "$(bundles windows)" = service ] ||
    die "the Windows installer has no place for another bundle than the service yet"
# shellcheck source=package-linux.sh
# shellcheck source=package-windows.sh
source "$RELEASE_DIR/package-$os.sh"
