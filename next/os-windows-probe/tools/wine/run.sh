#!/bin/sh
# Tries the probe in Wine, not Windows, without a network. Screenshots and
# programs are in the folder WORK.
#   docker build -t keyrx-probe-wine tools/wine
#   OUT=$WORK/out tools/build.sh; cp "$(tools/build.sh faults | tail -1)" $WORK/faults.exe
#   run.sh whole.sh | ends.sh | limit.sh | faults.sh faults.exe
set -eu
here=$(cd "$(dirname "$0")" && pwd)
work=${WORK:-/tmp/keyrx-wine}
mkdir -p "$work/shots"
exec docker run --rm --network none --memory 2g -e EXE="${2:-}" \
  -v "$here:/tools:ro" -v "$work:/in:ro" -v "$work/shots:/shots" --user root keyrx-probe-wine \
  sh -c 'chmod 777 /shots; exec su probe -c "EXE=$EXE WINEPREFIX=/home/probe/.wine WINEDEBUG=-all LANG=C.UTF-8 sh /tools/$0"' "$1"
