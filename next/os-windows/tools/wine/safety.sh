# Every layer of safety, by breaking what is above it.
. /tools/lib.sh
profile work 'A = "B"
CapsLock = "LCtrl"'
now() { date +%s%N; }
ms() { echo $((($(now) - $1) / 1000000)); }
plain() { clear; xdotool key a; sleep .05; [ "$(typed)" = "+1e -1e" ]; }
rules() { clear; xdotool key a; sleep .05; [ "$(typed)" = "+30 -30" ]; }
good() { front; within 15 rules || say "WRONG not remapping before $1"; echo 0 > /dev/null; }
hold() { xdotool keydown Caps_Lock; sleep .3; [ "$(held)" = LCtrl ] || say "WRONG not held before $1: $(held)"; }
start; desk; use work; good start
hold killed; t=$(now); kill -9 $(worker)
check "worker killed: its key is released after $(within 3 '[ -z "$(held)" ]'; ms $t) ms" '[ -z "$(held)" ]'; xdotool keyup Caps_Lock
check "worker killed: rules are back after $(within 9 rules; ms $t) ms" rules
hold stopped; w=$(worker); t=$(now); kill -STOP $w
check "worker frozen: ended after $(within 5 '! kill -0 $w 2> /dev/null'; ms $t) ms" '! kill -0 $w 2> /dev/null'
check "worker frozen: its key is released" 'within 1 "[ -z \"\$(held)\" ]"'; xdotool keyup Caps_Lock
good "watchdog killed"; hold "watchdog killed"; t=$(now); kill -9 $(watchdog)
check "watchdog killed: worker gone after $(within 5 '[ -z "$(worker)" ]'; ms $t) ms" '[ -z "$(worker)" ]'
check "watchdog killed: nothing held" '[ -z "$(held)" ]'; xdotool keyup Caps_Lock
check "watchdog killed: plain keyboard" plain
echo 0 > $home/state/crashes
start; good "watchdog stopped"; d=$(watchdog); t=$(now); kill -STOP $d
check "watchdog frozen: the worker ends after $(within 15 '[ -z "$(worker)" ]'; ms $t) ms" '[ -z "$(worker)" ]'
check "watchdog frozen: plain keyboard" plain; kill -CONT $d; sleep 1; k stop > /dev/null; within 5 '[ -z "$(watchdog)" ]'
for place in loop hook hook-thread; do
  rm -f $home/now; echo 0 > $home/state/crashes
  FAULT="KEYRX_FAULT=hang-$place KEYRX_FAULT_WHEN=Z:$home/now" start; good "$place hangs"; w=$(worker); t=$(now); touch $home/now; xdotool key a
  check "$place hangs: ended after $(within 6 '! kill -0 $w 2> /dev/null'; ms $t) ms" '! kill -0 $w 2> /dev/null'
  rm $home/now; k stop > /dev/null; within 5 '[ -z "$(watchdog)" ]'
done
rm -f $home/now; echo 0 > $home/state/crashes
FAULT="KEYRX_FAULT=panic-loop KEYRX_FAULT_WHEN=Z:$home/now" start; good "crashes"; echo 0 > $home/state/crashes; touch $home/now
check "crashes in a row: it stays off" 'within 20 "[ \"\$(mode)\" = pass_through ]"'; rm -f $home/now
check "crashes in a row: plain keyboard" plain
k resume > /dev/null; check "resume uses it again" 'within 3 rules'
k stop > /dev/null; within 5 '[ -z "$(watchdog)" ]'
check "nothing is held at the end" '[ -z "$(held)" ]'
exit $fails
