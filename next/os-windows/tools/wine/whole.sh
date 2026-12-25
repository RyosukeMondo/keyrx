# One session as a person has it: start, try, keep, type, pause, why, stop.
. /tools/lib.sh
profile work 'A = "B"
RShift = "LCtrl"
Space = { tap = "Space", hold = "LShift", after = 200 }'
printf 'version = 1\n[[keyboard]]\nmatch = "Keypad*"\n[keyboard.keys]\nA = "C"\n[[keyboard]]\nmatch = "*"\n[keyboard.keys]\nQ = "W"\n' > $home/profiles/two.toml
printf 'device_start("*");\nmap("VK_A", "VK_X");\ndevice_end();\n' > $home/profiles/script.rhai
check "without a service the CLI says so" 'k status | grep -q "no service"'
start; desk
check "it runs without a profile and takes nothing" '[ "$(mode)" = no_profile ]'
clear; xdotool key a; sleep .3; check "plain keys: $(typed)" '[ "$(typed)" = "+1e -1e" ]'
use work; check "a profile is kept" '[ "$(mode)" = remapping ]'
clear; xdotool key a; sleep .3; check "A gives B: $(typed)" '[ "$(typed)" = "+30 -30" ]'
clear; xdotool key space; sleep .4; check "tap: $(typed)" '[ "$(typed)" = "+39 -39" ]'
clear; xdotool keydown space; sleep .4; xdotool key c; xdotool keyup space; sleep .3
check "hold: $(typed)" '[ "$(typed)" = "+2a +2e -2e -2a" ]'
clear; xdotool keydown Shift_R; sleep .2; check "RShift is Ctrl: $(held)" 'held | grep -qw LCtrl'
k pause > /dev/null; sleep .3; check "a pause releases it" '! held | grep -qw LCtrl'; xdotool keyup Shift_R
clear; xdotool key a; sleep .3; check "paused: $(typed)" '[ "$(typed)" = "+1e -1e" ] && [ "$(mode)" = paused ]'
k resume > /dev/null; clear; xdotool keydown Control_L keydown Control_R key Escape keyup Control_R keyup Control_L; sleep .5
check "emergency keys" '[ "$(mode)" = emergency ] && [ -z "$(held)" ]'
clear; xdotool key a; sleep .3; check "plain after them: $(typed)" '[ "$(typed)" = "+1e -1e" ]'
k resume > /dev/null
clear; wine $home/desk.exe --send 1e -1e > /dev/null 2>&1; sleep .3
check "keys that a program sends pass untouched: $(typed)" '[ "$(typed)" = "+1e -1e" ]'
use script; clear; xdotool key a; sleep .3; check "a script, read in a process of its own: $(typed)" '[ "$(typed)" = "+2d -2d" ]'
use two; clear; xdotool key a q; sleep .3; check "rules for one keyboard are off: $(typed)" '[ "$(typed)" = "+1e -1e +11 -11" ]'
check "and status says so" 'k status | grep -q "Keypad.*two.toml, line 5.* is off"'; k status
timeout 40 wine $exe profiles use work > $home/use.log 2>&1 & sleep 2; clear; xdotool key a; sleep .3
check "on trial: $(typed)" '[ "$(typed)" = "+30 -30" ]'
kill -9 $(pgrep -f 'keyrx.exe profiles use work' | tail -1); sleep 1; clear; xdotool key q; sleep .3
check "whoever tried it is killed: the old one is back: $(typed)" '[ "$(typed)" = "+11 -11" ]'
check "no window of its own" '[ "$(xdotool search --onlyvisible --name keyrx | wc -l)" = 1 ]'
check "nothing crashed or froze" '! grep -q "crashed\|frozen" $home/run.log'
k devices; k stop > /dev/null; check "stop ends both" 'within 5 "[ -z \"\$(pgrep -f keyrx.exe)\" ]"'
clear; xdotool key a; sleep .3; check "plain at the end: $(typed)" '[ "$(typed)" = "+1e -1e" ] && [ -z "$(held)" ]'
check "crashes: none counted" '[ "$(cat $home/state/crashes)" = 0 ]'
exit $fails
