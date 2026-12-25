# Another program that changes keys, the start at sign-in, and what is left.
. /tools/lib.sh
profile work 'A = "B"
CapsLock = "LCtrl"'
run='HKCU\Software\Microsoft\Windows\CurrentVersion\Run'
entry() { wine reg query "$run" /v keyrx 2> /dev/null | tr -d '\r' | grep keyrx-background; }
# Only the name counts: it is the window that writes down keys.
cp $home/desk.exe $home/kanata.exe
other() { (cd $home && exec wine $home/kanata.exe "$home/other.txt" > /dev/null 2>&1) & }
start; desk; use work; check "it remaps alone" '[ "$(mode)" = remapping ]'
xdotool keydown Caps_Lock; sleep .3; other
check "another one starts: keyrx stands by" 'within 6 "[ \"\$(mode)\" = standing_by ]"'
check "nothing stays down: $(held)" '[ -z "$(held)" ]'; xdotool keyup Caps_Lock
check "it says the name" 'k status | grep -q "kanata is running"'; k status
front; clear; xdotool key a; sleep .3; check "plain keys: $(typed)" '[ "$(typed)" = "+1e -1e" ]'
k resume > /dev/null; front; clear; xdotool key a; sleep .3
check "use it anyway: $(typed)" '[ "$(typed)" = "+30 -30" ] && [ "$(mode)" = remapping ]'
check "the other one still runs" 'pgrep -f kanata.exe > /dev/null'
k stop > /dev/null; within 5 '[ -z "$(watchdog)" ]'
start; check "keyrx starts second: it stands by" '[ "$(mode)" = standing_by ]'
kill $(pgrep -f kanata.exe | tail -1)
check "the other one ends: it remaps" 'within 9 "[ \"\$(mode)\" = remapping ]"'
k stop > /dev/null; within 5 '[ -z "$(watchdog)" ]'
start --beside kanata; other; sleep 5; check "allowed at the start" '[ "$(mode)" = remapping ]'
check "no start at sign-in unless asked" '[ -z "$(entry)" ]'
k autostart; k autostart on; check "on: $(entry)" 'entry | grep -q "run --all-keyboards"'
k autostart off; check "off leaves nothing" '[ -z "$(entry)" ]'
k stop > /dev/null; within 5 '[ -z "$(watchdog)" ]'
(cd $home && exec wine $home/keyrx-background.exe run --all-keyboards > /dev/null 2>&1) &
check "the program without a window works the same" 'within 9 "[ -n \"\$(mode)\" ]"'
check "and shows no window" '[ "$(xdotool search --onlyvisible --name keyrx | wc -l)" = 2 ]'; shot background
k stop > /dev/null; check "stop ends it" 'within 5 "! pgrep -f keyrx-background.exe"'
exit $fails
