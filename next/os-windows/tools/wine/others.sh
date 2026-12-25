# Another program that changes keys, the start at sign-in, and what is left.
. /tools/lib.sh
profile work 'A = "B"
RShift = "LCtrl"'
run='HKCU\Software\Microsoft\Windows\CurrentVersion\Run'
entry() { said reg query "$run" /v keyrx | grep keyrx-background; }
# Only the name counts: it is the window that writes down keys.
cp $home/desk.exe $home/kanata.exe
other() { (cd $home && exec wine $home/kanata.exe "$home/other.txt" > /dev/null 2>&1) & }
start; desk; use work; check "it remaps alone" '[ "$(mode)" = remapping ]'
xdotool keydown Shift_R; sleep .3; other
check "another one starts: keyrx stands by" 'within 6 "[ \"\$(mode)\" = standing_by ]"'
check "nothing stays down: $(held)" '! held | grep -qw LCtrl'; xdotool keyup Shift_R
check "it says the name" 'k status | grep -q "kanata is running"'; k status
front; clear; xdotool key a; sleep .3; check "plain keys: $(typed)" '[ "$(typed)" = "+1e -1e" ]'
k resume > /dev/null; front; clear; xdotool key a; sleep .3
check "use it anyway: $(typed)" '[ "$(typed)" = "+30 -30" ] && [ "$(mode)" = remapping ]'
check "the other one still runs" 'pgrep -f kanata.exe > /dev/null'
halt
start; check "keyrx starts second: it stands by" '[ "$(mode)" = standing_by ]'
kill $(pgrep -f kanata.exe | tail -1)
check "the other one ends: it remaps" 'within 9 "[ \"\$(mode)\" = remapping ]"'
halt
start --beside kanata; other; sleep 5; check "allowed at the start" '[ "$(mode)" = remapping ]'
k stop > /dev/null; kill $(pgrep -f kanata.exe | tail -1)
# A script of AutoHotkey that was made into a program with its own name.
start; check "alone again" '[ "$(mode)" = remapping ]'
(cd $home && exec wine $home/trial.exe --window AutoHotkey > /dev/null 2>&1) &
check "a script as a program is seen" 'within 6 "[ \"\$(mode)\" = standing_by ]"'
check "and named" 'k status | grep -q "AutoHotkey"'
kill $(pgrep -f 'trial.exe --window' | tail -1); within 9 '[ "$(mode)" = remapping ]'
check "no start at sign-in unless asked" '[ -z "$(entry)" ]'
k autostart; k autostart on; check "on: $(entry)" 'entry | grep -q "run --all-keyboards"'
approved='HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
said reg add "$approved" /v keyrx /t REG_BINARY /d 030000000000000000000000 /f > /dev/null
check "switched off in the Task Manager: $(k autostart)" 'k autostart | grep -qi "not\|off"'
k autostart on; check "on again" '! k autostart | grep -qi "not\|off"'
k autostart off; check "off leaves nothing" '[ -z "$(entry)" ]'
halt
(cd $home && exec wine $home/keyrx-background.exe run --all-keyboards > /dev/null 2>&1) &
check "the program without a window works the same" 'within 9 "[ -n \"\$(mode)\" ]"'
check "and shows no window" '[ "$(xdotool search --onlyvisible --name keyrx | wc -l)" = 1 ]'; shot background
k stop > /dev/null; check "stop ends it" 'within 5 "! pgrep -f keyrx-background.exe"'
exit $fails
