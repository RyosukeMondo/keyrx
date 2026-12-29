# A window of an administrator, a key held into it, and the question of Windows (UAC).
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"
CapsLock = "LShift"'
start vm; watch; window
need "an ordinary window is in front: $(state)" 'is front=keyrx-desk && is trust=2000'
keys down kbd1 caps_lock; sleep .5; need "Shift is held" '[ "$(down_now)" = LShift ]'
# Over the first one; it writes to a file of its own.
high="$there\\high.txt"
desk_admin "Start-Process -WindowStyle Hidden $there\\desk.exe -ArgumentList $high"; sleep 1; in_front
need "a window of an administrator is in front: $(state)" 'is front=keyrx-desk && is trust=3000'
keys up kbd1 caps_lock; sleep 1; stuck=$(down_now)
echo "after the release, Windows holds: ${stuck:-nothing}"
told=$(said); echo "status: $told"
check "status says that an administrator is in front" 'grep -q administrator <<< "$told"'
if [ -n "$stuck" ]; then
  check "status says what helps" 'grep -q "real left Shift once" <<< "$told"'
  keys press kbd1 shift; sleep .5
  check "the real key helps: $(down_now)" '[ -z "$(down_now)" ]'
fi
admin "Clear-Content $high"; keys press kbd1 a; sleep .5
got_now=$(admin "Get-Content $high" | tr -d '\0' | cut -d' ' -f1 | paste -sd' ' -)
check "the administrator gets plain keys: $got_now" '[ "$got_now" = "+1e -1e" ]'
no_window; window; need "back: $(state)" 'is trust=2000'
check "nothing stays down: $(down_now)" '[ -z "$(down_now)" ]'
keys down kbd1 caps_lock; sleep .5
# A process of its own waits for the answer.
stay "powershell -ArgumentList '-Command','Start-Process cmd.exe -Verb RunAs'"; sleep 5; "$vm" screenshot "$work/uac.png"
need "the question of Windows has its own desktop: $(state)" 'is desktop=false'
keys up kbd1 caps_lock; keys press ps2 esc; sleep 2
check "UAC: nothing stays down: $(down_now)" '[ -z "$(down_now)" ]'
no_window; window; clear; keys press kbd1 a; got_now=$(typed)
check "rules are back: $got_now" '[ "$got_now" = "+30 -30" ]'
# As an administrator keyrx itself would obey every ordinary program.
stop; answer=$(desk_admin "& $exe run --all-keyboards")
check "started as an administrator: $answer" 'echo "$answer" | grep -q "as an administrator"'
test_ends
