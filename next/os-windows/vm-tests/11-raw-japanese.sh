# What a hook gets for the Japanese keys, press and release, before keyrx.
# Settles whether Shift+CapsLock comes in as one key and goes out as another.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"
CapsLock = "LCtrl"'
raw="$there\\raw.txt"
raw_of() { # KEYS...: what the hook got; without its number for Shift
  admin "Clear-Content $raw"; "$@"; sleep .5; admin "Get-Content $raw" | tr -d '\0' | paste -sd, -; }
hold() { keys down ps2 "$1"; sleep 2; keys up ps2 "$1"; }
upside() { keys down ps2 shift caps_lock; sleep .3; keys up ps2 shift; sleep .3; keys up ps2 caps_lock; }
stay "$there\\trial.exe -ArgumentList '--raw $raw'"; sleep 2
one=$(raw_of keys press ps2 a); need "the hook hears keys: $one" 'echo "$one" | grep -q "+ scan1e"'
for keys_now in caps_lock shift+caps_lock grave_accent; do
  echo "RAW   $keys_now: $(raw_of keys press ps2 $keys_now)"
done
echo "RAW   shift+caps_lock, Shift up first: $(raw_of upside)"
echo "RAW   grave_accent held for 2 s: $(raw_of hold grave_accent)"
no_trial; start vm; window; watch
keys down ps2 caps_lock; sleep .3; need "CapsLock gives Ctrl: $(down_now)" '[ "$(down_now)" = LCtrl ]'; keys up ps2 caps_lock
for way in 'keys press ps2 caps_lock' 'keys press ps2 shift+caps_lock' upside 'hold caps_lock'; do
  $way; sleep 4; check "$way: nothing stays down: $(down_now)" '[ -z "$(down_now)" ]'
done
clear; hold grave_accent; count=$(typed | grep -o '+29' | wc -l)
check "half/full-width held for 2 s arrives $count times (known limit: 2)" '[ "$count" -ge 1 ] && [ "$count" -le 2 ]'
no_window; works 'at the end'
test_ends
