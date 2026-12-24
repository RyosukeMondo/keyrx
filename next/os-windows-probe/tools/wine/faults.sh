# Threads that hang or fail on purpose.
. /tools/lib.sh
# In the measuring process: that one ends, the window stays and says so.
child() { # fault, seconds, code
  open two-keyboards,$1; next; sleep 2; xdotool key q
  for _ in $(seq $(($2 * 10))); do measuring || break; sleep .1; done; sleep .3; shot "fault-$1"
  check "$1: measuring process gone within $2 s" '! measuring && alive'
  save; sleep 1; stop; check "$1: closes" 'gone_within 3'; rm -f $dir/*.txt
}
child hang-hook 4; child hang-raw 4; child panic-hook 1; child panic-raw 1
# In the window: both end.
window() {
  open two-keyboards,$1; start=$(date +%s%N); next
  check "$1: both gone within $2 s, code $3" "gone_within $2 && [ \"\$(code)\" = $3 ]"
  say "      after $((($(date +%s%N) - start) / 1000000)) ms"
}
window hang-window 8 12; window panic-window 2 10
# The window hangs and somebody uses the way out. In Wine the thread of the
# front window fetches the keys, so another window must be in front.
wine notepad > /dev/null 2>&1 & sleep 4
open two-keyboards,hang-window; next; sleep 1
xdotool windowactivate "$(xdotool search --name Notepad | tail -1)"; sleep 1
xdotool keydown Control_L keydown Control_R key Escape; sleep .5
check "way out while the window hangs: measuring process gone within 0.5 s" '! measuring && alive'
check "and the window soon after" 'gone_within 6'
exit $fails
