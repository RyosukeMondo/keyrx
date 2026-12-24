#!/bin/sh
# Tries the probe in Wine, not Windows, without a network, each script in a
# container of its own at the same time. Screenshots, logs and programs are in
# the folder WORK.
#   docker build -t keyrx-probe-wine tools/wine
#   run.sh                 builds, then runs all
#   run.sh whole.sh ...    runs only these
# first.sh needs the first version (commit 02d24766 with first.patch) in
# WORK/first and is not run by default.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
export WORK="${WORK:-/tmp/keyrx-wine}"
mkdir -p "$WORK/shots" "$WORK/faults/examples"
if [ $# = 0 ]; then
  OUT="$WORK/pc" "$here/../build.sh"
  made=$("$here/../build.sh" faults | tail -1)
  cp "$made/keyrx-os-windows-probe.exe" "$WORK/faults/"
  cp "$made/examples/like_yamy.exe" "$WORK/faults/examples/"
  set -- pc.sh whole.sh why.sh yamy.sh ends.sh faults.sh limit.sh
fi
for script; do
  case $script in pc.sh) exe=pc ;; first.sh) exe=first ;; *) exe=faults ;; esac
  docker run --rm --network none --memory 2g -e EXE="${EXE:-$exe}" \
    -v "$here:/tools:ro" -v "$WORK:/in:ro" -v "$WORK/shots:/shots" --user root keyrx-probe-wine \
    sh -c 'chmod 777 /shots; exec su probe -c "EXE=$EXE WINEPREFIX=/home/probe/.wine WINEDEBUG=-all LANG=C.UTF-8 sh /tools/$0"' \
    "$script" > "$WORK/$script.log" 2>&1 &
done
wait
grep -h -c '^ok' $(printf "$WORK/%s.log " "$@") | paste -sd+ | sed 's/$/ checks ok/'
! grep '^WRONG' $(printf "$WORK/%s.log " "$@")
