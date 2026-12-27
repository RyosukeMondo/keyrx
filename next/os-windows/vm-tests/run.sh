#!/usr/bin/env bash
# Runs the tests in the Windows VM, one after the other; needs a VM that is up.
# A test proves first that its situation is there; else it says WRONG or SKIP.
#   WORK=/tmp/keyrx-vm KEYRX_VM=.../scripts/windows-vm.sh vm-tests/run.sh [NN-name.sh ...]
# The programs: OUT=$WORK tools/build.sh faults
set -u
here=$(cd "$(dirname "$0")" && pwd)
: "${WORK:?folder with keyrx.exe, keyrx-background.exe, desk.exe and trial.exe}"
export KEYRX_VM_SCRIPT=${KEYRX_VM:-$(git -C "$here" rev-parse --show-toplevel)/scripts/windows-vm.sh}
# One lasting connection for all commands: 0.15 s for each instead of 17.
export WORK; vm=$here/quick-vm.py; trap '"$vm" --end' EXIT
[ "$("$vm" run 'Test-Path C:\keyrx-test-vm' | tr -d '\r')" = True ] || { echo "this is not the test VM"; exit 2; }
# What a run before left behind keeps its files from being written.
"$vm" run 'Get-Process keyrx*, desk, trial* -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1'
programs=("$WORK"/keyrx.exe "$WORK"/keyrx-background.exe "$WORK"/desk.exe "$WORK"/trial.exe)
# For a moment nobody can write a program that was just stopped (probably
# Defender looks at it).
tries=0
until "$vm" copy "${programs[@]}" vm:C:/keyrx-tools/; do
  tries=$((tries + 1)); [ $tries -lt 10 ] || exit; sleep 3
done
cd "$here" || exit
# The quickest and most basic first, then those that need KEYRX_VM_PASSWORD,
# those that restart Windows, and the hour of load at the end.
order='10 01 22 21 06 04 13 11 02 05 14 15 07 09 17 23 24 25  03 20 19 26 27 28 29 30 31  12 08 18  16'
[ $# -gt 0 ] || set -- $(for n in $order; do echo "$n"-*.sh; done)
rm -f "$WORK"/*.sh.log
wrong=0 passed=0 skipped=0 table=
for test; do
  echo "== $test"
  began=$SECONDS
  KEYRX_VM=$vm bash "./$test" 2>&1 | tee "$WORK/$test.log"
  case ${PIPESTATUS[0]} in
    0) result=passed passed=$((passed + 1)) ;;
    3) result='NOT ALL TRIED' skipped=$((skipped + 1)) ;;
    *) result=WRONG wrong=$((wrong + 1)) ;;
  esac
  table+=$(printf '%-22s %-14s %4d s' "$test" "$result" $((SECONDS - began)))$'\n'
done
echo "== $(cat "$WORK"/*.sh.log | grep -c '^ok') checks ok"
printf %s "$table"
grep -h '^SKIP' "$WORK"/*.sh.log
echo "$passed of $# passed, $wrong with a fault, $skipped not or only partly tried"
[ "$wrong" = 0 ] || exit 1
[ "$skipped" = 0 ] || exit 3
