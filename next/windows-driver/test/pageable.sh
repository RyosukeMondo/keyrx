#!/bin/sh
# SPDX-License-Identifier: MIT OR AGPL-3.0-or-later
# pageable.sh DRIVER.C  Code in a PAGE section may be absent from memory, and
# running it at DISPATCH_LEVEL then stops Windows. No compiler here checks that.
# So: each function in PAGE says PAGED_CODE(), which the test watches, and each
# function that says it is in PAGE. Only DriverEntry may be in INIT.
set -eu
paged=$(sed -n 's/^#pragma alloc_text(PAGE, *\([A-Za-z]*\))$/\1/p' "$1" | sort)
saying=$(awk '/^[A-Za-z].*\(/ { name = $0; sub(/\(.*/, "", name); sub(/.*[ *]/, "", name) } /^ +PAGED_CODE\(\);/ { print name }' "$1" | sort)
others=$(grep 'alloc_text' "$1" | grep -v '^#pragma alloc_text(PAGE, *[A-Za-z]*)$' | grep -vx '#pragma alloc_text(INIT, DriverEntry)' || true)
[ -n "$paged" ] && [ "$paged" = "$saying" ] && [ -z "$others" ] ||
    { echo "pageable:" $paged "| PAGED_CODE in:" $saying "| other:" "$others"; exit 1; }
