# Which keys of a Japanese keyboard give a release, and whether all pass. The
# Windows of the VM has the Japanese layout.
. "$(dirname "$0")/lib.sh"
profile jis 'Henkan = "Enter"
Muhenkan = "Escape"
F13 = "F14"'
window
for key in grave_accent henkan muhenkan hiragana katakanahiragana yen ro caps_lock; do
  clear; keys press ps2 $key; seen=$(lines | paste -sd' ' -); echo "plain    $key: $seen"
  # The key has this code on no other layout.
  [ $key != grave_accent ] || need "the layout is Japanese" '[[ "$seen" == *"29 vkf"[34]* ]]'
done
start jis
for key in grave_accent hiragana katakanahiragana yen ro caps_lock; do
  clear; keys press ps2 $key; seen=$(lines | paste -sd' ' -); echo "remapped $key: $seen"
  check "$key arrives" '[ -n "$seen" ]'
  check "$key: nothing stays down" '[ -z "$(held)" ]'
done
clear; keys press ps2 henkan muhenkan; got_now=$(typed)
check "Henkan and Muhenkan have rules: $got_now" '[ "$got_now" = "+1c -1c +01 -01" ]'
test_ends
