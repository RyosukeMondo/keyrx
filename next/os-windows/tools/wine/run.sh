#!/bin/sh
# Tries keyrx in Wine, not Windows, without a network, each script in a
# container of its own. Screenshots, logs and programs are in the folder WORK.
#   docker build -t keyrx-probe-wine tools/wine
#   run.sh                 builds, then runs all
#   run.sh whole.sh ...    runs only these
# Heavy: run it through work/slow.sh.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
export WORK="${WORK:-/tmp/keyrx-wine-host}"
mkdir -p "$WORK/shots" "$WORK/in/tests"
if [ $# = 0 ]; then
  OUT="$WORK/in" "$here/../build.sh" faults
  "$here/../build.sh" tests "$WORK/in/tests"
  set -- unit.sh whole.sh safety.sh others.sh
fi
for script; do
  timeout 420 docker run --rm --init --network none --memory 2g \
    -v "$here:/tools:ro" -v "$WORK/in:/in:ro" -v "$WORK/shots:/shots" --user root keyrx-probe-wine \
    sh -c 'chmod 777 /shots; exec su probe -c "sh /tools/$0"' "$script" > "$WORK/$script.log" 2>&1 &
done
wait
for script; do echo "== $script"; cat "$WORK/$script.log"; done
grep -h -c '^ok' $(printf "$WORK/%s.log " "$@") | paste -sd+ | sed 's/$/ checks ok/'
! grep '^WRONG' $(printf "$WORK/%s.log " "$@")
