# Windows takes the hook away and tells nobody. The hook is made slow for that,
# and Windows waits for a short time only.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"'
limit() { admin "Set-ItemProperty 'HKCU:\\Control Panel\\Desktop' LowLevelHooksTimeout $1 -Type DWord"; restart; }
# Also when the test ends early: the next restart has the usual time again.
trap 'admin "Remove-ItemProperty '"'HKCU:\\Control Panel\\Desktop'"' LowLevelHooksTimeout" > /dev/null' EXIT
limit 100
admin "Remove-Item $there\\now -ErrorAction SilentlyContinue" > /dev/null
FAULT="\$env:KEYRX_FAULT = 'slow-hook'; \$env:KEYRX_FAULT_WHEN = '$there\\now';" start vm
window; clear; keys press kbd1 a; need "the rules work: $(typed)" '[ "$(typed)" = "+30 -30" ]'
admin "New-Item $there\\now" > /dev/null
# Short, for a key that repeats would keep the hook busy without a pause, and
# keyrx would take that for a hook that hangs.
for _ in 1 2 3 4 5 6 7 8 9 10 11 12; do keys press kbd1 x; sleep 1; done
admin "Remove-Item $there\\now" > /dev/null; clear
keys press kbd1 a; got_now=$(typed)
if [ "$got_now" = "+1e -1e" ]; then
  keys press kbd1 x; sleep 5; keys press kbd1 x; sleep 5
  clear; keys press kbd1 a; got_now=$(typed)
  check "the hook is set again by itself: $got_now" '[ "$got_now" = "+30 -30" ]'
  check "status says so" 'k status | grep -q "set again"'
elif k status | grep -q "set again"; then echo "ok    Windows took the hook away, and it was back before the first key"
else echo "this Windows did not take the slow hook away ($got_now)"; fi
no_window; stop
# So it is taken away here, and keyrx is not told either.
FAULT="\$env:KEYRX_FAULT = 'lose-hook'; \$env:KEYRX_FAULT_WHEN = '$there\\now';" start vm
window; admin "New-Item $there\\now" > /dev/null
# Somebody at the mouse is enough for keyrx to look, so this can be short.
for _ in 1 2 3 4 5 6 7 8 9 10; do clear; keys press kbd1 a; got_now=$(typed); [ "$got_now" = "+30 -30" ] || break; done
need "the hook is gone: $got_now" '[ "$got_now" = "+1e -1e" ]'
began=$SECONDS
back() { clear; keys press kbd1 a; got_now=$(typed); [ "$got_now" = "+30 -30" ]; }
check "it is set again" 'within 15 back'; echo "that took $((SECONDS - began)) s of use"
check "status says so" 'k status | grep -q "set again"'
admin "Remove-Item $there\\now" > /dev/null
test_ends
