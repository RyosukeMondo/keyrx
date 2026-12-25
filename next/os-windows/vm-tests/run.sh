#!/usr/bin/env bash
# Runs the tests in the Windows VM, one after the other; needs a VM that is up.
# A test proves first that its situation is there; else it says WRONG or SKIP.
#   WORK=/tmp/keyrx-vm KEYRX_VM=.../scripts/windows-vm.sh vm-tests/run.sh [NN-name.sh ...]
# The programs: OUT=$WORK tools/build.sh faults
set -u
here=$(cd "$(dirname "$0")" && pwd)
: "${WORK:?folder with keyrx.exe, keyrx-background.exe, desk.exe and trial.exe}"
vm=${KEYRX_VM:-$(git -C "$here" rev-parse --show-toplevel)/scripts/windows-vm.sh}
[ "$("$vm" run 'Test-Path C:\keyrx-test-vm' | tr -d '\r')" = True ] || { echo "this is not the test VM"; exit 2; }
"$vm" copy "$WORK"/keyrx.exe "$WORK"/keyrx-background.exe "$WORK"/desk.exe "$WORK"/trial.exe vm:C:/keyrx-tools/ || exit
cd "$here" || exit
[ $# -gt 0 ] || set -- [0-9]*.sh
wrong=0
for test; do
  echo "== $test"
  KEYRX_VM=$vm bash "./$test" 2>&1 | tee "$WORK/$test.log"
  [ "${PIPESTATUS[0]}" = 0 ] || wrong=$((wrong + 1))
done
echo "$(cat "$WORK"/*.sh.log | grep -c '^ok') checks ok, $wrong of $# tests with a fault"
grep -h '^SKIP' "$WORK"/*.sh.log && echo "what was skipped is NOT tested"
exit "$wrong"
