# Another program with a hook that is slow. It must not switch keyrx off.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"'
desk "Start-Process -WindowStyle Hidden $there\\trial.exe -ArgumentList '--slow-hook 900' -RedirectStandardOutput $there\\slow.txt"
sleep 2; need "the other hook is there" 'admin "Get-Content $there\\slow.txt" | grep -q ready'
window
start vm; 
for _ in $(seq 12); do keys press kbd1 a c a c; sleep 2; [ "$(ends)" -lt 2 ] || break; done; sleep 5
check "crashes counted: $(crashes)" '[ "$(crashes)" -le 1 ]'
check "the keyboard is still used: $(mode)" '[ "$(mode)" = remapping ]'
calls=$(admin "Get-Content $there\\slow.txt" | grep -c slow)
need "the slow hook got keys: $calls" '[ "$calls" -gt 0 ]'
check "every end of a worker was put down to it: $(excused) of $(ends)" '[ "$(excused)" = "$(ends)" ]'
[ "$(ends)" -gt 0 ] || skip_part 'Windows did not wait long enough for the slow hook, so no worker was ended'
no_trial; sleep 5; began=$SECONDS first=
# Windows can have taken the hook away and tells nobody; the next key shows it.
back() { clear; keys press kbd1 a; got_now=$(typed); first=${first:-$got_now}; [ "$got_now" = "+30 -30" ]; }
check "without it: first key $first, then $got_now" 'within 10 back'
echo "the first key: $first; the rules were back after $((SECONDS - began)) s; $(k status | grep -o 'note.*')"
test_ends
