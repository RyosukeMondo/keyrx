# The ways to stop the program for the PC, but the time limit.
. /tools/lib.sh
result() { ls $dir | grep -q txt; }

open A=1; stop; sleep 1; shot stop-on-start
check "stop on the first page: says so, still open" alive
stop; check "then it closes" 'gone_within 3 && [ "$(code)" = 0 ]'

open A=1; begin; sleep 6; type_for 3; stop; sleep 1; shot stop-while-typing
check "stop while typing leaves no file" '! result'
threads=$(ls /proc/$(pgrep -f "$name" | tail -1)/task | wc -l); say "      threads of the program after stop: $threads"
stop; check "then it closes" 'gone_within 3 && [ "$(code)" = 0 ]'

open A=1; begin; sleep 6; type_for 2
xdotool keydown Control_L keydown Control_R key Escape keyup Control_R keyup Control_L; sleep 1; shot way-out
check "both Ctrl and Esc: no file, window still there" '! result && alive'
stop; check "it was the stopped page: one click closes it" 'gone_within 3 && [ "$(code)" = 0 ]'

open A=1; begin; sleep 6; xdotool key Tab key space key Return key Escape; sleep 1; shot keys-press-nothing
check "Tab, space, Enter, Esc press no button" alive
place; xdotool mousemove $((X + 750)) $((Y - 26)) click 1
check "closing the window ends it at once" 'gone_within 3 && [ "$(code)" = 0 ]'
check "and leaves no file" '! result'

open A=1; begin; sleep 6; type_for 1
(cd $dir; timeout 6 wine $name) > /dev/null 2>&1 & sleep 3; shot second-start
check "a second start only says it runs already" '[ "$(xdotool search --name キーボードの測定 | wc -l)" = 2 ]'
wait $! ; type_for 1
kill -9 $(pgrep -f "$name"); check "SIGKILL while typing ends it" 'gone_within 2'
# Another program gets its keys at once: no hook is left.
wine notepad > /dev/null 2>&1 & sleep 5
start=$(date +%s%N); xdotool type --delay 5 "after the kill"; sleep 1; shot after-kill
check "and leaves no file" '! result'
open A=1; check "it starts again after SIGKILL" alive
stop; stop; sleep 2; pkill -9 -f "$name"; sleep 1

open A=1; begin; sleep 6; type_for 1; sleep 1; shot count-before
wine notepad > /dev/null 2>&1 & sleep 4; xdotool type "in another window"; sleep 1; shot count-after
xdotool windowactivate "$(xdotool search --name キーボードの測定 | tail -1)"; sleep 1; shot count-again
say "      compare the counts in count-before.png and count-again.png"
xdotool windowactivate "$(xdotool search --name Notepad | tail -1)"; sleep 1
xdotool keydown Control_L keydown Control_R key Escape keyup Control_R keyup Control_L; sleep 1; shot way-out-from-another-window
check "the way out works from another window too" '! result && alive'
exit $fails
