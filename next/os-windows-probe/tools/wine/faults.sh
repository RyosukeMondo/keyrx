# Threads that hang or fail on purpose. Uses the version for the tests.
. /tools/lib.sh
# What breaks, how soon the program must be gone, its exit code.
try() {
  open KEYRX_PROBE_FAULT=$1; begin; sleep 5.5
  start=$(date +%s%N); xdotool key q; 
  check "$1: gone within $2 s, code $3" "gone_within $2 && [ \$(code) = $3 ]"
  say "      after $(( ($(date +%s%N) - start) / 1000000 )) ms"
  check "$1: no file" '! ls $dir | grep -q txt'
}
try hang-window 7 12
try hang-hook 4 13
try hang-raw 4 14
try panic-window 1 10
try panic-hook 2 10
try panic-raw 2 10
# The window hangs and somebody uses the way out. In Wine the thread of the
# front window fetches the keys, so another window must be in front.
wine notepad > /dev/null 2>&1 & sleep 4
open KEYRX_PROBE_FAULT=hang-window; begin; sleep 3
xdotool windowactivate "$(xdotool search --name 'Notepad' | tail -1)"; sleep 2.5
xdotool keydown Control_L keydown Control_R key Escape
check "way out while the window hangs: gone within 2 s, code 15" 'gone_within 2 && [ "$(code)" = 15 ]'
exit $fails
