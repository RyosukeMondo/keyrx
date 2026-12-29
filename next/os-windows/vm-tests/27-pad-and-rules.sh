# Shift made by a rule, with the number pad and NumLock on. First what a hook gets
# from Windows around it (RAW lines), then what must come of it: nothing stays down.
#   PAD_KEYS="spc" PAD_WAYS="quick" PAD_RULES='LShift = "X"'   only these, or with other rules
. "$(dirname "$0")/lib.sh"
rules='Space = { tap = "Space", hold = "LShift", after = 1000 }
CapsLock = "RShift"'
profile pad 'A = "B"'$'\n'"${PAD_RULES:-$rules}"
no_trial # of a run that was cut off: two of them would write into one file
raw="$there\\raw.txt"
raw_of() { # KEYS...: what the hook that was set last got, so before keyrx
  admin "Clear-Content $raw"; keys play ps2 "$@"; sleep .3
  admin "Get-Content $raw" | tr -d '\0' | sed 's/scan//;s/vk//;s/flags/f/' | paste -sd, -
}
hears() { # the console of an administrator in front would hide every key
  stay "$there\\trial.exe -ArgumentList '--raw $raw'"; sleep 1; in_front
  local heard; heard=$(raw_of +b -b); need "the hook hears keys: $heard" 'echo "$heard" | grep -q "+ 30"'
}
declare -A way=(
  # Within the time in which Space can still be a tap: all goes out in one batch.
  [quick]='+K 100 +kp_4 60 -kp_4 60 -K'
  [quick_first_up]='+K 100 +kp_4 60 -K 60 -kp_4'
  [quick_twice]='+K 100 +kp_4 60 -kp_4 60 +kp_4 60 -kp_4 60 +kp_7 60 -kp_7 60 -K'
  [inside]='+K 1100 +kp_4 60 -kp_4 60 -K'
  [no_pause]='+K 1100 +kp_4 -kp_4 +kp_7 -kp_7 +kp_4 -kp_4 -K'
  [first_up]='+K 1100 +kp_4 60 -K 60 -kp_4'
  [letter]='+K 1100 +kp_4 60 +a -a 60 -kp_4 60 -K'
)
order=${PAD_WAYS:-quick quick_first_up quick_twice inside no_pause first_up letter}
watch; window
is numlock=1 || keys press ps2 num_lock; within 3 'is numlock=1'; need "NumLock is on" 'is numlock=1'
if [ -z "${PAD_KEYS:-}" ]; then
  hears
  for name in $order; do echo "RAW   without keyrx, $name: $(raw_of ${way[$name]//K/shift})"; done
  no_trial; watch
fi
start pad
# Set after keyrx, so Windows asks it first: it sees all, also what keyrx stops.
hears
for key in ${PAD_KEYS:-spc caps_lock shift}; do
  for name in $order; do
    echo "RAW   $key, $name: $(raw_of ${way[$name]//K/$key})"
    clear; keys play ps2 +a -a; got_now=$(typed); stays=$(down_now)
    check "$key, $name: nothing stays down: $stays; A gives a plain b: $got_now" '[ -z "$stays" ] && [ "$got_now" = "+30 -30" ]'
    [ -z "$stays" ] || keys press ps2 shift shift_r
  done
done
test_ends
