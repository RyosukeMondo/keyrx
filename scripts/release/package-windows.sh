#!/usr/bin/env bash
# Sourced by package.sh: ver, payloads, work, DIST_DIR and SOURCE_DATE_EPOCH are set.
# shellcheck disable=SC2154

payload=$payloads/service
name=keyrx-$ver-windows-x86_64
python3 -I "$RELEASE_DIR/zipdir.py" "$payload" "$DIST_DIR/$name.zip" "$name" "$SOURCE_DATE_EPOCH"

cp -a "$payload" "$work/payload"
cp "$RELEASE_DIR/installer.nsi" "$work/"
# The installer deletes exactly what it wrote, so both lists come from the folder.
# tr '\\' is one backslash, for Windows paths.
# shellcheck disable=SC1003
(
    cd "$work/payload" || exit 1
    find . -type f | sed 's|^\./||' | sort | tr / '\\' >../files.txt
    find . -mindepth 1 -type d | sed 's|^\./||' | sort -r | tr / '\\' >../dirs.txt
)
python3 -I "$RELEASE_DIR/nsis_lists.py" "$work"
setup=$work/$name-setup.exe
numeric=${ver%%[-+]*}
options=(-V2 "-DVERSION=$ver" "-DNUMERIC=$numeric.0" "-DOUTFILE=$setup")
# The uninstaller is written while makensis runs, so its signer runs in there too.
if [ -n "${KEYRX_UNINSTALLER_SIGN_CMD:-}" ]; then
    options+=("-DSIGN_UNINSTALLER=$KEYRX_UNINSTALLER_SIGN_CMD")
fi
in_tools "$work" -- makensis "${options[@]}" "$work/installer.nsi" >&2 || die "makensis failed"
sign_if_configured "$setup"
mv "$setup" "$DIST_DIR/"
echo "windows packages: $DIST_DIR"
