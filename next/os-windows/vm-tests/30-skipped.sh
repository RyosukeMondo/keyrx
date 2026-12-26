# A hook of another program, set after keyrx, is asked first and is so slow that
# Windows does not wait. What keyrx did not hear must not leave a key dead.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"
C = "LCtrl"'
start vm; watch; window
for round in 1 2 3; do
  desk "Start-Process -WindowStyle Hidden $there\\trial.exe -ArgumentList '--slow-hook 900' -RedirectStandardOutput $there\\slow.txt"
  sleep 2; need "round $round: the other hook is there" 'admin "Get-Content $there\\slow.txt" | grep -q ready'
  clear; keys play ps2 +b 100 -b 100 +c 100 -c 100 +a 100 -a; sleep 12
  echo "note: while it is slow: $(typed)"
  # A release that nobody told of costs the next stroke of its key the rule.
  no_trial; watch; sleep 4; keys press ps2 b c a; sleep 1
  clear; keys press ps2 a; got_now=$(typed); stays=$(down_now)
  check "round $round: without it A gives B: $got_now; down: $stays" '[ "$got_now" = "+30 -30" ] && [ -z "$stays" ]'
done
echo "note: $(k status | grep -i note)"
test_ends
