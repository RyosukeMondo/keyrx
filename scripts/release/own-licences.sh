#!/usr/bin/env bash
# Usage: own-licences.sh [REPOSITORY]   Every file of a folder in own-licences
# carries its SPDX line, and the licence text is there.
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
repo=${1:-$here/../..}
problems=0
while read -r folder text spdx; do
    if [ ! -s "$repo/$folder/$text" ]; then
        echo "FAIL: $folder has no $text"
        problems=$((problems + 1))
    fi
    count=0
    while IFS= read -r file; do
        count=$((count + 1))
        [ "$file" = "$folder/$text" ] && continue
        if ! head -n 3 "$repo/$file" | grep -qE "SPDX-License-Identifier: $spdx( |\$)"; then
            echo "FAIL: $file does not say '$spdx' in its first lines"
            problems=$((problems + 1))
        fi
    done < <(git -C "$repo" ls-files --cached --others --exclude-standard -- "$folder")
    [ "$count" -gt 0 ] || { echo "FAIL: no files in $folder"; problems=$((problems + 1)); }
    echo "$folder: $count files, $spdx"
done < <(grep -Ev '^[[:space:]]*(#|$)' "$here/own-licences")
[ "$problems" -eq 0 ]
