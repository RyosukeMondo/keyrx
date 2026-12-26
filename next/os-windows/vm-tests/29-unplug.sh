# A keyboard is pulled out while a key on it is held. What Windows makes of it
# without keyrx is the measure for keyrx.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"
CapsLock = "LCtrl"'
pull() { # KEY; leaves what is down after it in $left, and after the next press of it in $next
  clear; keys down kbd1 "$1"; sleep .3; keys unplug kbd1; sleep 3; left=$(held)
  keys plug kbd1; sleep 5; in_front; keys press kbd1 "$1"; sleep .5; next=$(held)
}
window; plain=()
for key in a ctrl; do
  pull $key; echo "note: without keyrx, $key: down after it '$left', after the next press '$next'"; plain+=("$left")
  check "$key: the next press ends it" '[ -z "$next" ]'
done
no_window; start vm; window
for pair in "a B 0" "caps_lock LCtrl 1"; do
  read -r key made at <<< "$pair"
  pull "$key"; echo "note: with keyrx, $key = $made: down after it '$left', after the next press '$next'"
  check "$key = $made: not worse than Windows alone" '[ -z "$left" ] || [ -n "${plain[at]}" ]'
  check "$key = $made: the next press ends it" '[ -z "$next" ]'
done
clear; keys press kbd1 a; check "the rules go on: $(typed)" '[ "$(typed)" = "+30 -30" ]'
test_ends
