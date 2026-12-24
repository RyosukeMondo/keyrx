#!/usr/bin/env bash
# Usage: test-check.sh   (after all.sh: needs its $KEYRX_DIST and $KEYRX_BUILD_DIR)
# Breaks copies of the finished files in one way each and requires check.sh to
# fail with the message that fits.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
# shellcheck source=tools.sh
source "$RELEASE_DIR/tools.sh"

ver=$(version)
[ -f "$DIST_DIR/SHA256SUMS" ] || die "run all.sh first"
[ -d "$BUILD_DIR/package/windows" ] || die "run all.sh with the same KEYRX_BUILD_DIR first"
export KEYRX_ALLOW_DIRTY=1
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
failures=0
linux=keyrx-$ver-linux-x86_64
windows=keyrx-$ver-windows-x86_64

fresh() {
    rm -rf "$tmp/dist" "$tmp/x"
    cp -a "$DIST_DIR" "$tmp/dist"
    mkdir "$tmp/x"
}
# The list is left out of what find reads.
# shellcheck disable=SC2094
sums() {
    (cd "$tmp/dist" && find . -maxdepth 1 -type f ! -name SHA256SUMS -printf '%f\0' |
        LC_ALL=C sort -z | xargs -0 sha256sum >SHA256SUMS)
}
# expect NAME PATTERN: check.sh must fail and say PATTERN.
expect() {
    local out
    if out=$("$RELEASE_DIR/check.sh" "$tmp/dist" 2>&1); then
        echo "NOT CAUGHT: $1"
        failures=$((failures + 1))
    elif ! grep -qE -- "$2" <<<"$out"; then
        echo "WRONG REASON: $1"
        printf '%s\n' "$out"
        failures=$((failures + 1))
    else
        echo "caught: $1"
    fi
}
# retar COMMAND...: change the folder inside the Linux tarball, then repack.
retar() {
    fresh
    tar -xzf "$tmp/dist/$linux.tar.gz" -C "$tmp/x"
    (cd "$tmp/x/$linux" && "$@")
    tar -C "$tmp/x" -czf "$tmp/dist/$linux.tar.gz" "$linux"
    sums
}
redeb() {
    fresh
    dpkg-deb -R "$tmp/dist/keyrx_${ver}_amd64.deb" "$tmp/x/deb"
    (cd "$tmp/x/deb" && "$@")
    dpkg-deb --root-owner-group --build "$tmp/x/deb" "$tmp/dist/keyrx_${ver}_amd64.deb" >/dev/null
    sums
}
# An installer built without one of its files.
resetup() {
    fresh
    cp -a "$BUILD_DIR/package/windows" "$tmp/x/work"
    sed -i "/File \"payload\\\\$1\"/d" "$tmp/x/work/install-files.nsh"
    sed -i '/MUI_PAGE_LICENSE/d' "$tmp/x/work/installer.nsi"
    in_tools "$tmp/x" -- makensis -V1 "-DVERSION=$ver" -DNUMERIC=1.0.0.0 \
        "-DOUTFILE=$tmp/x/setup.exe" "$tmp/x/work/installer.nsi" >/dev/null
    cp "$tmp/x/setup.exe" "$tmp/dist/$windows-setup.exe"
    sums
}

fresh
"$RELEASE_DIR/check.sh" "$tmp/dist" >/dev/null || die "the untouched files do not pass"
echo "untouched files pass"

retar rm LICENSE && expect "no LICENSE in the tarball" "tar.gz: no LICENSE"
retar rm THIRD-PARTY-LICENSES && expect "no licence list" "no THIRD-PARTY-LICENSES"
retar truncate -s 0 SOURCE && expect "no offer of source" "no SOURCE"
redeb rm usr/share/doc/keyrx/LICENSE && expect "no LICENSE in the deb" "deb: no LICENSE"
resetup LICENSE && expect "no LICENSE in the installer" "setup.exe: no LICENSE"
retar sed -i "1s/keyrx $ver/keyrx 9.9.9/" SOURCE && expect "wrong version in SOURCE" "another version"
redeb sed -i 's/^Version: .*/Version: 9.9.9/' DEBIAN/control && expect "wrong deb version" "version is not"
fresh && cp "$tmp/dist/$windows.zip" "$tmp/dist/keyrx-9.9.9-windows-x86_64.zip" && sums &&
    expect "a file of another version" "unexpected file"
fresh && sed -i "s/\"version\": \"$ver\"/\"version\": \"9.9.9\"/" "$tmp/dist/$linux.cdx.json" &&
    sums && expect "wrong SBOM version" "cdx.json: wrong version"
retar sh -c 'echo "/home/somebody/src/x.rs" >note' && expect "a home path" "private paths"
retar sh -c 'printf "\0\0/Users/somebody/x\0" >>keyrx-lab' && expect "a path in a program" "private paths"
retar sh -c "echo built by $(id -un)@$(uname -n) >note" && expect "user and machine name" "private paths"
retar sh -c 'echo "C:\\Users\\somebody\\x" >note' && expect "a Windows home path" "private paths"
retar sed -i 's/^  commit:  .*/  commit:  0000000/' SOURCE && expect "two commits" "different commits"
retar cp /bin/false keyrx-lab && expect "a program that does not start" "help fails"
fresh && echo x >>"$tmp/dist/$windows.zip" && expect "a changed file" "checksum differs"
fresh && rm "$tmp/dist/$windows.zip" && sums && expect "a missing package" "missing $windows.zip"
fresh && rm "$tmp/dist/SHA256SUMS" && expect "no checksums" "no SHA256SUMS"
fresh && rm "$tmp/dist/keyrx-$ver-source.tar.gz" && sums && expect "no source archive" "missing keyrx-$ver-source"
if [ -n "$(git -C "$REPO" status --porcelain)" ]; then
    fresh && KEYRX_ALLOW_DIRTY=0 expect "uncommitted changes" "uncommitted"
else
    retar sed -i 's/^  commit:  .*/&-dirty/' SOURCE && KEYRX_ALLOW_DIRTY=0 expect "uncommitted changes" "uncommitted"
fi

# Failures before there are files.
printf 'no-such-package x\n' >"$tmp/products"
if KEYRX_PRODUCTS=$tmp/products "$RELEASE_DIR/payload.sh" linux >/dev/null 2>&1; then
    echo "NOT CAUGHT: unknown product"
    failures=$((failures + 1))
else
    echo "caught: unknown product"
fi
python3 -I "$RELEASE_DIR/test_notices.py" "$RELEASE_DIR" || failures=$((failures + 1))

[ $failures -eq 0 ] || die "$failures case(s) not caught"
echo "all cases caught"
