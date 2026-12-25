# Another program with a hook that is slow. It must not switch keyrx off.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"'
desk "Start-Process -WindowStyle Hidden $there\\trial.exe -ArgumentList '--slow-hook 900' -RedirectStandardOutput $there\\slow.txt"
sleep 2; need "the other hook is there" 'admin "Get-Content $there\\slow.txt" | grep -q ready'
window
start vm; k status | head -3
for _ in 1 2 3 4 5; do keys press kbd1 a c a c; sleep 2; done; sleep 5
check "crashes counted: $(crashes)" '[ "$(crashes)" -le 1 ]'
check "the keyboard is still used: $(mode)" '[ "$(mode)" = remapping ]'
admin "Get-Content $there\\run.log" | grep -c 'too slow' | sed 's/^/ends put down to the other program: /'
no_trial; sleep 5; clear; keys press kbd1 a; got_now=$(typed)
check "without it: $got_now" '[ "$got_now" = "+30 -30" ]'
test_ends
