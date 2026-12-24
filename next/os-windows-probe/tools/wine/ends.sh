# The ways to stop it. Uses the version for the trials, for two keyboards.
. /tools/lib.sh
two=two-keyboards
begin() { open $two; pass_check; next; sleep 6; type_for 2; check "$1: two processes" 'measuring && [ -n "$(main_pid)" ]'; }
begin stop; stop; sleep 1; shot end-stop
check "stop: measuring process gone, no file, window says so" '! measuring && alive && [ "$(files)" = 0 ]'
stop; check "stop: then it closes" 'gone_within 3 && [ "$(code)" = 0 ]'
begin close; place; xdotool mousemove $((X + 750)) $((Y - 26)) click 1
check "x: both gone at once, no file" 'gone_within 3 && [ "$(code)" = 0 ] && [ "$(files)" = 0 ]'
wayout() { xdotool keydown Control_L keydown Control_R key Escape keyup Control_R keyup Control_L; sleep 1; }
begin way-out; wayout; shot end-way-out
check "way out: measuring process gone, window says so" '! measuring && alive && [ "$(files)" = 0 ]'
stop; gone_within 3
begin other-window; shot count-before; wine notepad > /dev/null 2>&1 & sleep 9; xdotool type "in another window"; sleep .5
xdotool windowactivate "$(xdotool search --name キーボードの測定 | tail -1)"; sleep 1; shot count-again
xdotool windowactivate "$(xdotool search --name Notepad | tail -1)"; sleep 1; wayout
check "way out from another window" '! measuring && alive'
pkill -9 -f "$name"; sleep 1
begin kill-window; kill -9 $(main_pid); check "window process killed: measuring process gone too" 'gone_within 2'
begin kill-child; kill -9 $(child_pid); sleep 1; shot end-child-killed
check "measuring process killed: window says so" '! measuring && alive && [ "$(files)" = 0 ]'
save; sleep 1; check "and still saves the record" '[ "$(files)" = 1 ]'
(cd $dir; timeout 4 wine $name > /dev/null 2>&1) & sleep 3; shot end-second-start
check "second start only says it runs already" '[ "$(xdotool search --name キーボードの測定 | wc -l)" = 2 ]'
wait $!; pkill -9 -f "$name"; sleep 1
xdotool windowactivate "$(xdotool search --name Notepad | tail -1)"; sleep .5; xdotool type " after all"; sleep 1; shot end-typing-works
exit $fails
