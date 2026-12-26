# Keys typed in the moment when keyrx gives the keyboard back must not get lost.
# The loop is slow, so that some are always waiting then.
#   KEYRX_PROGRAM=C:\keyrx-tools\keyrx-old.exe   another version in its place
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"'
[ -z "${KEYRX_PROGRAM:-}" ] || admin "Copy-Item -Force '$KEYRX_PROGRAM' $exe"
admin "Remove-Item $there\\now -ErrorAction SilentlyContinue" > /dev/null
FAULT="\$env:KEYRX_FAULT = 'slow-loop'; \$env:KEYRX_FAULT_WHEN = '$there\\now';" start vm
window; lost=0 both=0
for round in 1 2 3 4 5 6 7 8 9 10; do
  k resume > /dev/null; within 5 '[ "$(mode)" = remapping ]'
  clear; admin "New-Item -Force $there\\now" > /dev/null
  KEYRX_KEY_MS=25 keys type kbd1 aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa & typing=$!
  sleep ".$((RANDOM % 5 + 5))"; k pause > /dev/null; wait $typing
  admin "Remove-Item $there\\now" > /dev/null
  downs=$(lines | grep -c '^+'); ruled=$(lines | grep -c '^+30'); echo "round $round: $downs of 30 arrived, $ruled by the rule"
  [ "$downs" = 30 ] || lost=$((lost + 1))
  [ "$ruled" -eq 0 ] || [ "$ruled" -eq 30 ] || both=$((both + 1))
done
need "in $both of 10 rounds the pause came while keys were typed" '[ "$both" -ge 5 ]'
check "rounds with a lost key: $lost" '[ "$lost" = 0 ]'
check "nothing stays down: $(held)" '[ -z "$(held)" ]'
test_ends
