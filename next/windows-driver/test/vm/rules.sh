# SPDX-License-Identifier: MIT OR AGPL-3.0-or-later
# Rules for one keyboard, with the numbers of the driver. Run like the tests in next/os-windows/vm-tests, whose lib.sh it uses:
#   WORK=... KEYRX_VM=.../quick-vm.py KEYRX_VM_SCRIPT=.../windows-vm.sh bash rules.sh [without]
# kbd1 and another keyboard must be marked. `without`: after the driver is removed; then no key may change.
. "$(git -C "$(dirname "$0")" rev-parse --show-toplevel)/next/os-windows/vm-tests/lib.sh"
one=$(admin 'Get-PnpDevice -Class Keyboard -PresentOnly | Where-Object {
  (Get-PnpDeviceProperty -InstanceId $_.InstanceId -KeyName DEVPKEY_Device_Parent).Data -like "*KEYRX-1" } | ForEach-Object InstanceId')
part=$(cut -d'\' -f3 <<< "$one")
[[ $part == *'&'* ]] || { echo "WRONG no kbd1: $one"; exit 1; }
printf "version = 1\n[[keyboard]]\nmatch = '*%s*'\n[keyboard.keys]\nCapsLock = \"LCtrl\"\nA = \"B\"\n" "$part" > "$work/only1.toml"
"$vm" copy "$work/only1.toml" vm:C:/keyrx-tools/profiles/
lamp_off; launch only1; k status | sed 's/^/      /'
watch; window; need "the watcher runs: $(state)" 'state | grep -q "^at="'
types() { # KEYBOARD WHAT
  want=$2; clear; keys press "$1" a; got_now=$(typed); check "$1: A gives $want: $got_now" '[ "$got_now" = "$want" ]'
}
caps() { keys down "$1" caps_lock; sleep .3; now=$(down_now); keys up "$1" caps_lock; sleep .3; }

if [ "${1:-}" = without ]; then
  for keyboard in kbd1 kbd2 kbd3 ps2; do types $keyboard '+1e -1e'; done
  caps kbd1; check "kbd1: CapsLock is no Ctrl: ${now:-nothing}" '[[ "$now" != *Ctrl* ]]'
  test_ends
fi
need "in use: $(mode)" '[ "$(mode)" = remapping ]'
types kbd1 '+30 -30'
for keyboard in kbd2 kbd3 ps2; do types $keyboard '+1e -1e'; done
caps kbd1; check "kbd1: CapsLock is Ctrl: $now" '[ "$now" = LCtrl ]'
check "and nothing stays down: $(down_now)" '[ -z "$(down_now)" ]'
check "its lamp did not change" '[ "$(lamp)" = False ]'; window
caps kbd2; check "kbd2: CapsLock is no Ctrl: ${now:-nothing}" '[[ "$now" != *Ctrl* ]]'
keys press kbd2 shift+caps_lock; sleep .5
check "kbd2: Shift+CapsLock switches the lamp" '[ "$(lamp)" = True ]'; keys press kbd2 shift+caps_lock; window
clear; keys down kbd1 a; keys down kbd2 a; keys up kbd1 a; keys up kbd2 a
got_now=$(typed | tr ' ' '\n' | awk '!seen[$1]++' | paste -sd' ') # without the repeats of a slow VM
check "A on both at once: $got_now" '[ "$got_now" = "+30 +1e -30 -1e" ]'
keys unplug kbd1; sleep 2; types kbd2 '+1e -1e'; keys plug kbd1; sleep 6; in_front
types kbd1 '+30 -30'; types kbd2 '+1e -1e'
k status | sed 's/^/      /'
test_ends
