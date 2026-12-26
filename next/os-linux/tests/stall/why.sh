#!/usr/bin/env bash
# measure.sh, and then the reason for every tap that nobody got: why.sh [COMMIT].
# Everything measure.sh knows, and HUMAN=1: a quick typist.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
all=$(mktemp)
trap 'rm -f -- "$all"' EXIT
SHOWN=. MORE="$here/trace.py" "$here/measure.sh" "$@" >"$all"
grep -a HANDOVER "$all"
python3 "$here/why.py" "$all"
