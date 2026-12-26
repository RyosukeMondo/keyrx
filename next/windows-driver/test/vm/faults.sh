# SPDX-License-Identifier: MIT OR AGPL-3.0-or-later
# What can go wrong with the driver in, and after each fault every keyboard has to type. Only in the test VM.
#   WORK=... KEYRX_VM=.../quick-vm.py KEYRX_VM_SCRIPT=.../windows-vm.sh KEYRX_VM_PASSWORD=... bash faults.sh [PART...]
# Parts: plug crash verifier signature, and by itself hibernate. `signature` starts Windows without test signing, so
# that the driver cannot load, takes the way back, and leaves a Windows without the driver: restore the snapshot after it.
. "$(dirname "$0")/../../../os-windows/vm-tests/lib.sh"
rounds=${KEYRX_PLUGS:-40}
drv() { admin "powershell -NoProfile -ExecutionPolicy Bypass -File C:\\keyrx-drv\\keyrx-vm.ps1 $*"; }
# crashes, silent and doubled keyboards, keyboards with a problem, marked ones that are plugged in, numbers told
facts() {
  drv status | python3 -c '
import json, sys
s = json.load(sys.stdin); boards = s["Keyboards"]
print("crashes=%d silent=%d doubled=%d problem=%d marked=%d numbers=%d" % (s["CrashesIn14Days"], len(s["Silent"]),
    len(s["Doubled"]), sum(b["Problem"] != 0 for b in boards), sum(b["Marked"] for b in boards), len(s["Numbers"])))'
}
types() { # KEYBOARD WHAT
  clear; keys press "$1" a; got_now=$(typed); [ "$got_now" = "$2" ]
}
all_type() { # WHEN KEYBOARD...
  local when=$1 keyboard; shift
  window
  for keyboard; do check "$when: $keyboard types" 'types $keyboard "+1e -1e"'; done
  check "$when: nothing stays down: $(held)" '[ -z "$(held)" ]'; no_window
}
healthy() { # WHEN
  now=$(facts); check "$1: $now" '[ "$now" = "$at_first" ]'
}
rules_for_one() {
  local one part
  one=$(admin 'Get-PnpDevice -Class Keyboard -PresentOnly | Where-Object {
    (Get-PnpDeviceProperty -InstanceId $_.InstanceId -KeyName DEVPKEY_Device_Parent).Data -like "*KEYRX-1" } | ForEach-Object InstanceId')
  part=$(cut -d'\' -f3 <<< "$one"); need "kbd1 is there: $one" '[[ "$part" == *"&"* ]]'
  printf "version = 1\n[[keyboard]]\nmatch = '*%s*'\n[keyboard.keys]\nCapsLock = \"LCtrl\"\nA = \"B\"\n" "$part" > "$work/only1.toml"
  "$vm" copy "$work/only1.toml" vm:C:/keyrx-tools/profiles/
  start only1
}

# Unplugged and plugged in while its own key is held and the others type.
plug() {
  window
  local sent came
  sent=$(ssh "$KEYRX_VM_HOST" "docker exec -i -e PYTHONPATH=/vm keyrx-winvm python3 - $rounds ${KEYRX_SEED:-1}" < "$(dirname "$0")/plugs.py")
  need "it was done $rounds times, the others pressed B $sent times" '[ "${sent:-0}" -gt $rounds ]'
  sleep 5; came=$(lines | grep -c '^-30'); check "their keys came: $came of $sent" '[ "$came" = "$sent" ]'
  # Windows alone keeps it down, too: vm-tests/29-unplug.sh.
  echo "note: down after it: $(held)"
  healthy "$rounds times out and in while keys were down"; all_type "after it" ps2 kbd1 kbd2 kbd3
}

# The programs of keyrx end in the worst moment. The driver does not know them.
crash() {
  rules_for_one; window; need "the rule works on kbd1 only" 'types kbd1 "+30 -30" && types kbd2 "+1e -1e"'
  local first; first=$(worker)
  keys down kbd1 a; sleep .3; need "B is held: $(held)" '[ "$(held)" = B ]'
  admin "Stop-Process -Force -Id $first"; sleep 1
  # The hand still holds A, and without the rule it is an A.
  check "worker killed: B is let go: $(held)" '[[ "$(held)" != *B* ]]'; keys up kbd1 a
  check "there is a new worker and the rule is back" 'within 15 "[ -n \"\$(worker)\" ] && [ \"\$(worker)\" != $first ] && types kbd1 \"+30 -30\""'
  keys down kbd1 a; sleep .3
  admin 'Get-Process keyrx* | Stop-Process -Force'; sleep 1; keys up kbd1 a
  check "all of keyrx killed at once: none is left" '[ -z "$(admin "(Get-Process keyrx* -ErrorAction SilentlyContinue).Id")" ]'
  # Nobody is left to release B, so a user would press it once.
  echo "note: down after that: $(held)"; keys press ps2 b; no_window
  healthy "after the crashes"; all_type "without keyrx" ps2 kbd1 kbd2 kbd3
}

# With Memory Integrity this VM restarts in place of it, without the driver just the same: start it with KEYRX_VM_NESTED=0.
hibernate() {
  is_off() { [ -z "$(ssh "$KEYRX_VM_HOST" docker ps -q --filter name=keyrx-winvm)" ]; }
  desktop() { admin 'Get-Process explorer | ForEach-Object { "$($_.Id) $($_.StartTime.Ticks)" }'; }
  local old new; admin 'powercfg /hibernate on'
  rules_for_one; watch; window; old=$(desktop)
  keys down kbd1 caps_lock; keys press kbd1 c; need "Ctrl is held by kbd1: $(state)" 'within 5 "[ \"\$(down_now)\" = LCtrl ]"'
  admin 'shutdown /h' > /dev/null || true
  within 180 is_off || skip 'this machine does not hibernate'
  "$vm" --end; "$KEYRX_VM_SCRIPT" up --offline > /dev/null 2>&1; within 200 is_up; sleep 15
  new=$(desktop); need "it woke up and did not start anew: $new" '[ -n "$new" ] && [ "$new" = "$old" ]'
  if is locked=yes; then keys press ps2 ctrl; type_password; fi
  need "awake: $(state)" 'is locked=no'
  check "nothing stays down: $(down_now)" '[ -z "$(down_now)" ]'
  window; check "the rule is back on kbd1: $got_now" 'types kbd1 "+30 -30"'; check "and not on kbd2" 'types kbd2 "+1e -1e"'
  stop; healthy "after hibernation"; all_type "after hibernation" ps2 kbd1 kbd2 kbd3
}

# Windows starts and does not accept the driver any more: the names stand at keyboards whose filter cannot load.
signature() {
  local spare; spare=$(admin 'Get-PnpDevice -Class Keyboard -PresentOnly | Where-Object InstanceId -like "ACPI*" | ForEach-Object InstanceId')
  # The design: the built-in keyboard never has the name. An earlier test wrote it there by hand.
  admin ". C:\\keyrx-drv\\windows.ps1; . C:\\keyrx-drv\\lib.ps1; Write-Names '$spare' @()"
  admin 'bcdedit /set testsigning off' > /dev/null; restart
  now=$(facts); need "the driver cannot load, its keyboards are dead: $now" '[[ "$now" == *problem=3* ]]'
  window; for one in kbd1 kbd2 kbd3; do types $one "+1e -1e" && echo "note: $one types"; done; no_window
  all_type "the spare" ps2
  keys unplug kbd3; sleep 2; keys plug kbd3 7; sleep 8; all_type "a keyboard in a new port" kbd3
  keys unplug kbd3; sleep 2; keys plug kbd3; sleep 5
  drv remove; for one in kbd1 kbd2 kbd3; do keys unplug $one; sleep 2; keys plug $one; sleep 5; done
  now=$(facts); check "after the way back: $now" '[[ "$now" == *problem=0\ marked=0* ]]'
  all_type "after the way back" ps2 kbd1 kbd2 kbd3
}

verifier() {
  said=$(admin 'verifier /querysettings; verifier /query'); echo "$said" | sed 's/^/      /' | head -60
  check "Driver Verifier watched keyrxmark" 'grep -qi keyrxmark <<< "$said"'
  check "no minidump: $(admin '(Get-ChildItem C:\Windows\Minidump -ErrorAction SilentlyContinue).Name')" '[ "$(facts | cut -d" " -f1)" = "$(cut -d" " -f1 <<< "$at_first")" ]'
}

"$vm" copy "$work"/keyrx.exe "$work"/keyrx-background.exe "$work"/desk.exe "$work"/trial.exe vm:C:/keyrx-tools/
at_first=$(facts); need "the driver works: $at_first" '[[ "$at_first" == *"silent=0 doubled=0 problem=0"* && "$at_first" != *numbers=0* ]]'
[ $# -gt 0 ] || set -- plug crash verifier signature
for part; do echo "-- $part"; "$part"; done
test_ends
