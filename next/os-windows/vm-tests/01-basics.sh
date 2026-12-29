# Every keyboard, USB and PS/2, tap or hold, repeat, pause, emergency keys.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"
CapsLock = "LCtrl"
Space = { tap = "Space", hold = "LShift", after = 200 }'
# Else PrintScreen opens the Snipping Tool, which takes the front.
desk "Set-ItemProperty 'HKCU:\\Control Panel\\Keyboard' PrintScreenKeyForSnippingEnabled 0 -Type DWord"
start vm; window
check "it remaps: $(mode)" '[ "$(mode)" = remapping ]'
for keyboard in ps2 kbd1 kbd2 kbd3; do
  clear; keys press $keyboard a; got_now=$(typed)
  check "$keyboard: A gives B: $got_now" '[ "$got_now" = "+30 -30" ]'
done
clear; keys down kbd1 a; sleep 2; keys up kbd1 a; got_now=$(typed)
check "it repeats B: $(echo "$got_now" | wc -w) events" '[ "$(echo "$got_now" | grep -o "+30" | wc -l)" -gt 10 ] && [ "${got_now##* }" = -30 ]'
clear; keys down kbd1 spc; sleep .5; keys press kbd1 c; keys up kbd1 spc; got_now=$(typed)
check "hold: $got_now" 'echo "$got_now" | grep -q "^+2a .*+2e -2e -2a$"'
clear; keys press kbd1 spc a spc; got_now=$(typed)
check "order: $got_now" '[ "$got_now" = "+39 -39 +30 -30 +39 -39" ]'
clear; keys press kbd1 insert delete up kp_1 kp_enter num_lock num_lock; got_now=$(typed)
check "two-byte keys: $got_now" '[ "$got_now" = "+e052 -e052 +e053 -e053 +e048 -e048 +4f -4f +e01c -e01c +e045 -e045 +e045 -e045" ]'
clear; keys press kbd1 pause print; got_now=$(lines)
check "Pause and PrintScreen: $(echo "$got_now" | paste -sd' ' -)" 'echo "$got_now" | grep -q vk13 && echo "$got_now" | grep -q vk2c'
keys down kbd1 caps_lock; check "held: $(held)" '[ "$(held)" = LCtrl ]'
k pause > /dev/null; check "a pause releases it: $(held)" '[ -z "$(held)" ]'; keys up kbd1 caps_lock
k resume > /dev/null; keys down kbd1 ctrl ctrl_r esc; keys up kbd1 esc ctrl_r ctrl
check "emergency keys: $(mode)" '[ "$(mode)" = emergency ] && [ -z "$(held)" ]'
clear; keys press kbd1 a; got_now=$(typed); check "plain: $got_now" '[ "$got_now" = "+1e -1e" ]'
test_ends
