# CapsLock held on a Japanese layout, which by itself tells no release. Ctrl
# must last as long as the key is down, and never longer.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"
CapsLock = "LCtrl"'
FAULT="\$env:KEYRX_FAULT = 'hang-hook'; \$env:KEYRX_FAULT_WHEN = '$there\\now';"
admin "Remove-Item $there\\now -ErrorAction SilentlyContinue" > /dev/null
lamp_off; start vm; watch; window
ctrl() { check "$1: Ctrl is down: $(down_now)" '[ "$(down_now)" = LCtrl ]'; }
free() { check "$1: nothing is down: $(down_now)" '[ -z "$(down_now)" ]'; }

keys down kbd1 caps_lock; keys press kbd1 c d e; sleep 2; ctrl 'other keys typed'
keys up kbd1 caps_lock; sleep .3; free 'other keys typed, then up'

keys down kbd1 caps_lock; for at in 3 6 10; do sleep 3; ctrl "alone for $at s"; done
keys up kbd1 caps_lock; sleep .3; free 'after 10 s alone'

keys down kbd1 caps_lock; keys press kbd1 ctrl alt; sleep .3; ctrl 'with a real Ctrl and Alt'
keys down kbd1 ctrl; keys up kbd1 caps_lock; keys up kbd1 ctrl; sleep .3; free 'up beside a real Ctrl'

# Both keyboards: the first release may end it early, but nothing may stay.
keys down kbd1 caps_lock; keys down ps2 caps_lock; sleep .3; ctrl 'on two keyboards'
keys up kbd1 caps_lock; sleep .5; echo "one of two is up, Windows holds: $(down_now)"
keys up ps2 caps_lock; sleep .3; free 'both are up'

check "the lamp did not change" '[ "$(lamp)" = False ]'
keys down kbd1 caps_lock; sleep .3; ctrl 'before a window of an administrator'
desk_admin "Start-Process -WindowStyle Hidden $there\\desk.exe -ArgumentList $there\\high.txt"; sleep 1; in_front
need "it is in front: $(state)" 'is trust=3000'
keys up kbd1 caps_lock; sleep 5; echo "released there, 5 s later Windows holds: $(down_now)"
no_window; window; sleep 1; free 'back from the administrator'; echo "lamp on: $(lamp)"

keys down kbd1 caps_lock; sleep .3; ctrl 'before the hang'; before=$(worker)
admin "New-Item $there\\now" > /dev/null; keys press kbd1 a; keys up kbd1 caps_lock; began=$SECONDS
check "released during a hang: nothing is down after some seconds" 'within 10 "[ -z \"\$(down_now)\" ]"'
echo "it took about $((SECONDS - began)) s"
admin "Remove-Item $there\\now" > /dev/null
another() { after=$(worker); [[ "$after" =~ ^[0-9]+$ ]] && [ "$after" != "$before" ]; }
check "that was a hang: worker $before was ended" 'within 10 another'
test_ends
