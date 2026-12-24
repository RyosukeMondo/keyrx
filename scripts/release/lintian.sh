#!/usr/bin/env bash
# Usage: lintian.sh   Runs lintian on the finished .deb, in the tools container.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
# shellcheck source=tools.sh
source "$RELEASE_DIR/tools.sh"

deb=$DIST_DIR/keyrx_$(version)_amd64.deb
[ -f "$deb" ] || die "no $deb"
in_tools "$DIST_DIR" -- lintian --fail-on error "$deb"
