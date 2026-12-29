# Shift with the number pad: Windows lifts Shift around such a key itself.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"'
watch; window
numlock() { lamp=$1; is "numlock=$lamp" || keys press kbd1 num_lock; sleep 1; need "NumLock is $lamp" 'is "numlock=$lamp"'; }
# What a program acts on: every key, with S before it if Shift is down then. How often
# Shift itself moves between the keys says nothing to a program, and it differs.
round() { clear; keys press kbd1 shift+kp_4 shift+kp_7 kp_4 a
  lines | awk '$1 ~ /2a$/ { down = $1 ~ /^\+/; next } { print (down ? "S" : "") $1, $2 }' | paste -sd' ' -; }
for on in 1 0; do
  numlock $on; plain[on]=$(round); echo "NumLock $on without keyrx: ${plain[on]}"
done
start vm
for on in 1 0; do
  numlock $on; got_now=$(round)
  # A gives B, the rest has to be the same.
  want=${plain[on]/+1e vk41 -1e vk41/+30 vk42 -30 vk42}
  need "A was in it" '[ "$want" != "${plain[on]}" ]'
  check "NumLock $on: $got_now" '[ "$got_now" = "$want" ]'
  check "nothing stays down: $(down_now)" '[ -z "$(down_now)" ]'
done
test_ends
