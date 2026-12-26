# The worker is killed or frozen while it holds a key. The hook that
# Windows takes away: 12-hook-lost.sh.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"
CapsLock = "LShift"'
start vm; window
before=$(worker)
# The other key ends the repeats, or the next worker would obey the key again.
keys down kbd1 caps_lock; keys press kbd1 c; check "held: $(held)" '[ "$(held)" = LShift ]'
took=$(desk "& $there\\desk.exe --end $before"); keys up kbd1 caps_lock
check "worker killed: released after $took ms" '[[ "$took" =~ ^[0-9]+$ ]] && [ "$took" -le 2000 ]'
sleep 2; clear; keys press kbd1 a; got_now=$(typed)
check "rules are back: $got_now" '[ "$got_now" = "+30 -30" ]'
check "another worker: $before, now $(worker)" '[[ "$(worker)" =~ ^[0-9]+$ ]] && [ "$(worker)" != "$before" ]'
stop
for place in loop hook hook-thread; do
  admin "Remove-Item $there\\now -ErrorAction SilentlyContinue" > /dev/null
  FAULT="\$env:KEYRX_FAULT = 'hang-$place'; \$env:KEYRX_FAULT_WHEN = '$there\\now';" start vm
  before=$(worker); admin "New-Item $there\\now" > /dev/null; keys press kbd1 a; sleep 2.5
  clear; keys press kbd1 c; got_now=$(typed)
  check "$place hangs: the keyboard works after 2.5 s: $got_now" '[ "$got_now" = "+2e -2e" ]'
  check "$place hung: worker $before was ended" 'log | grep -q "frozen\|hangs\|crashed" && [ "$(worker)" != "$before" ]'
  admin "Remove-Item $there\\now" > /dev/null; stop
done
check "nothing is held at the end: $(held)" '[ -z "$(held)" ]'
test_ends
