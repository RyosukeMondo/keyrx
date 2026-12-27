# A hook of another program, set after keyrx, is asked first and is so slow that
# Windows does not wait. What keyrx did not hear it learns from Raw Input, so
# nothing stays down and no key is dead: nobody has to press anything again.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"
C = "LCtrl"'
start vm; watch; window
slow_hook() {
  desk "Start-Process -WindowStyle Hidden $there\\trial.exe -ArgumentList '--slow-hook 900' -RedirectStandardOutput $there\\slow.txt"
  sleep 2; need "round $round: the other hook is there" 'admin "Get-Content $there\\slow.txt" | grep -q ready'
}
for round in 1 2 3; do
  # Pressed in time, released past the hook. B ends the repeats of C, which
  # would tell, too.
  keys down ps2 c; sleep .3; keys press ps2 b; sleep .5
  need "round $round: C gives Ctrl: $(down_now)" '[ "$(down_now)" = LCtrl ]'
  slow_hook; keys up ps2 c; sleep 6
  check "round $round: its release went past, and Ctrl is up: '$(down_now)'" '[ -z "$(down_now)" ]'
  clear; keys play ps2 +b 100 -b 100 +c 100 -c 100 +a 100 -a; sleep 12
  echo "note: while it is slow: $(typed)"
  # That ended the watcher, too.
  no_trial; watch; sleep 4
  check "round $round: without it nothing is down: '$(down_now)'" '[ -z "$(down_now)" ]'
  clear; for key in b c a; do keys press ps2 $key; sleep .3; done; got_now=$(typed); stays=$(down_now)
  check "round $round: the first strokes have their rules: $got_now; down: $stays" \
    '[ "$got_now" = "+30 -30 +1d -1d +30 -30" ] && [ -z "$stays" ]'
done
echo "note: $(k status | grep -i note)"
test_ends
