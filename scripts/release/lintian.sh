#!/usr/bin/env bash
# Usage: lintian.sh   Runs lintian on the finished .deb files, desktop-file-validate
# and appstreamcli on the window's, all in the tools container.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
# shellcheck source=tools.sh
source "$RELEASE_DIR/tools.sh"

ver=$(version)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
for bundle in $(bundles linux); do
    deb=$DIST_DIR/keyrx-${bundle}_${ver}_amd64.deb
    [ -f "$deb" ] || die "no $deb"
    echo "== ${deb##*/}"
    in_tools "$DIST_DIR" -- lintian --fail-on error "$deb"
done
app=$DIST_DIR/keyrx-app_${ver}_amd64.deb
if [ -f "$app" ]; then
    dpkg-deb -x "$app" "$tmp"
    in_tools "$tmp" -- desktop-file-validate "$tmp/usr/share/applications/org.keyrx.app.desktop"
    in_tools "$tmp" -- appstreamcli validate --no-net \
        "$tmp/usr/share/metainfo/org.keyrx.app.metainfo.xml"
fi
