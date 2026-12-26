# The computer goes to its disk while a key is held, is off, and starts again.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"
CapsLock = "LCtrl"'
admin 'powercfg /hibernate on'
# The desktop is still the same process only if Windows did not start anew.
desktop() { admin 'Get-Process explorer | ForEach-Object { "$($_.Id) $($_.StartTime.Ticks)" }'; }
is_off() { "$vm" status 2> /dev/null | grep -q '^VM: *off'; }
start vm; watch; window
old=$(desktop) first=$(worker)
keys down kbd1 caps_lock; keys press kbd1 c; sleep .5; need "Ctrl is held" '[ "$(down_now)" = LCtrl ]'
admin 'shutdown /h' > /dev/null || true
if ! within 120 is_off; then skip 'this machine does not hibernate'; fi
# Windows can hang while it comes back, with nothing of keyrx there, too: document 29.
# Nothing is known about keyrx then. The tests after this get a Windows that started anew.
if ! "$vm" up > /dev/null 2>&1; then
  "$vm" --end; "$vm" up > /dev/null 2>&1; within 120 is_up; restart
  skip 'Windows did not come back from its hibernation'
fi
within 120 is_up; sleep 10
new=$(desktop); need "it woke up and did not start anew: $new" '[ -n "$new" ] && [ "$new" = "$old" ]'
if is locked=yes; then keys press ps2 ctrl; type_password; fi
need "awake: $(state)" 'is locked=no'
check "nothing stays down: $(down_now)" '[ -z "$(down_now)" ]'
window; clear; keys press kbd1 a; got_now=$(typed)
check "rules are back: $got_now" '[ "$got_now" = "+30 -30" ]'
echo "worker before $first, after $(worker)"
bad=$(log | grep 'crashed\|frozen')
check "it is no crash: $bad" '[ -z "$bad" ]'
test_ends
