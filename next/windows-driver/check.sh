#!/bin/sh
# Everything that can be checked on Linux without the WDK. Needs a C compiler
# and rustc. Writes only into a new temporary folder.
set -eu
unset LD_PRELOAD # the memory checker must come first
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

warn="-std=c11 -Wall -Wextra -Werror -Wno-unused-value -fsanitize=address,undefined"
# shellcheck disable=SC2086
${CC:-cc} $warn -o "$work/mark" "$here/test/test_mark.c"
"$work/mark" "$here/test/mark-vectors.list"

rustc --edition 2021 -D warnings --test -o "$work/mark-rs" "$here/test/mark.rs"
"$work/mark-rs" --quiet

for header in ntddk wdf initguid devpropdef ntddkbd kbdmou; do
    echo '#include "fake_wdk.h"' >"$work/$header.h"
done
# shellcheck disable=SC2086
${CC:-cc} $warn -I "$work" -I "$here/test" -o "$work/driver" "$here/test/test_driver.c"
"$work/driver"
"$here/test/mistakes.sh" "$work"

# One version in two files.
version=$(sed -n 's/.*VERSION_TEXT "\(.*\)".*/\1/p' "$here/version.h")
grep -q "^DriverVer *=.*,$version\$" "$here/keyrxmark.inf" || { echo "version.h and keyrxmark.inf differ"; exit 1; }
grep -q "NUMBERS $(echo "$version" | sed 's/\./, /g')\$" "$here/version.h" || { echo "version.h differs in itself"; exit 1; }
echo "version $version: ok"
