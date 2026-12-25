# A window of an administrator, and the question of Windows (UAC).
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"
CapsLock = "LShift"'
start vm
desk_admin "Start-Process -WindowStyle Hidden $there\\desk.exe -ArgumentList $got"; sleep 2
clear; keys press kbd1 a; got_now=$(typed)
check "the administrator gets plain keys: $got_now" '[ "$got_now" = "+1e -1e" ]'
check "status says so" 'k status | grep -q administrator'
no_window; window
keys down kbd1 caps_lock; sleep .5
stay 'cmd.exe -Verb RunAs'; sleep 3; "$vm" screenshot "$work/uac.png"
keys up kbd1 caps_lock; keys press ps2 esc; sleep 2
check "UAC: nothing stays down: $(held)" '[ -z "$(held)" ]'
no_window; window; clear; keys press kbd1 a; got_now=$(typed)
check "rules are back: $got_now" '[ "$got_now" = "+30 -30" ]'
test_ends
