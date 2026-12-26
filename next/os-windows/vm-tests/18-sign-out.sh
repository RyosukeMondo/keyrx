# Signing out and switching off are no crashes.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"'
start vm; k autostart on; stop
# As a script, as the start menu, and as an update that waits for nobody.
ways=('Restart-Computer -Force' 'shutdown /r /t 0' 'shutdown /r /f /t 0')
for round in 1 2 3; do
  restart "${ways[round - 1]}"; echo "after ${ways[round - 1]}, crashes counted: $(k --json status | grep -o 'crashes_in_a_row":[0-9]*')"
  need "round $round: it runs after the start: $(mode)" 'within 30 "[ -n \"\$(mode)\" ]"'
  works "round $round"
done
restart; check "three times switched off: $(mode)" 'within 30 "[ \"\$(mode)\" = remapping ]"'
check "no crash is counted" '! k status | grep -q crashes'
if [ -n "$password" ]; then
  for round in 1 2 3; do
    desk 'logoff' > /dev/null || true
    need "round $round: signed out" 'within 60 signed_out && within 30 sign_in_screen'
    type_password; need "round $round: signed in" 'within 120 "! signed_out"'; began=$SECONDS
    # Windows itself decides when it starts the programs of a user.
    within 90 '[ -n "$(mode)" ]' || true
    need "round $round: it runs after $((SECONDS - began)) s: $(mode)" '[ -n "$(mode)" ]'
    works "round $round"
  done
  check "three times signed out: $(mode)" '[ "$(mode)" = remapping ]'
  check "no crash is counted" '! k status | grep -q crashes'
else skip_part 'signing out; KEYRX_VM_PASSWORD is not set'; fi
k autostart off
test_ends
