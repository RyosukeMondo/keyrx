# Keys released where nobody sees it: lock screen and Ctrl+Alt+Del.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"
CapsLock = "LShift"'
password=${KEYRX_VM_PASSWORD:?the password of tester, to unlock}
unlock() { keys press ps2 esc; sleep 3; keys type ps2 "$password"; keys press ps2 ret; sleep 5; }
start vm; window
# The third is what a change to another user does to this session.
for way in meta_l+l lock-command disconnect; do
  keys down kbd1 caps_lock; sleep .5
  case $way in
    meta_l+l) keys press kbd2 $way ;;
    lock-command) desk 'rundll32 user32.dll,LockWorkStation' ;;
    disconnect) desk 'tsdiscon' ;;
  esac
  sleep 3; keys up kbd1 caps_lock; unlock
  check "$way: nothing stays down: $(held)" '[ -z "$(held)" ]'
  clear; keys press kbd1 a; got_now=$(typed)
  check "$way: rules are back: $got_now" '[ "$got_now" = "+30 -30" ]'
done
keys down kbd1 caps_lock; keys press ps2 ctrl+alt+delete; sleep 3; keys up kbd1 caps_lock
keys press ps2 esc; sleep 2
check "Ctrl+Alt+Del: nothing stays down: $(held)" '[ -z "$(held)" ]'
clear; keys press kbd1 a; got_now=$(typed)
check "Ctrl+Alt+Del: rules are back: $got_now" '[ "$got_now" = "+30 -30" ]'
test_ends
