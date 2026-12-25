# Every layer of safety, by breaking what is above it.
. /tools/lib.sh
# RShift gives LCtrl. X does not repeat RShift, but Wine itself may add an LShift
# to match what X says; so only LCtrl counts.
has_ctrl() { held | grep -qw LCtrl; }
profile work 'A = "B"
RShift = "LCtrl"'
now() { date +%s%N; }
ms() { echo $((($(now) - $1) / 1000000)); }
plain() { sleep .3; clear; xdotool key a; sleep .05; [ "$(typed)" = "+1e -1e" ]; }
rules() { clear; xdotool key a; sleep .05; [ "$(typed)" = "+30 -30" ]; }
good() { front; within 15 rules || say "WRONG not remapping before $1"; echo 0 > /dev/null; }
hold() { xdotool keydown Shift_R; sleep .3; has_ctrl || say "WRONG not held before $1: $(held)"; }
start; desk; use work; good start
hold killed; t=$(now); kill -9 $(worker)
check "worker killed: its key is released after $(within 3 '! has_ctrl'; ms $t) ms" '! has_ctrl'; xdotool keyup Shift_R
check "worker killed: rules are back after $(within 9 rules; ms $t) ms" rules
hold stopped; w=$(worker); t=$(now); kill -STOP $w
check "worker frozen: ended after $(within 5 '! kill -0 $w 2> /dev/null'; ms $t) ms" '! kill -0 $w 2> /dev/null'
check "worker frozen: its key is released" 'within 1 "! has_ctrl"'; xdotool keyup Shift_R
good "watchdog killed"; hold "watchdog killed"; t=$(now); kill -9 $(watchdog)
check "watchdog killed: worker gone after $(within 5 '[ -z "$(worker)" ]'; ms $t) ms" '[ -z "$(worker)" ]'
check "watchdog killed: nothing held" '! has_ctrl'; xdotool keyup Shift_R
check "watchdog killed: plain keyboard" plain
echo 0 > $home/state/crashes
start; good "watchdog stopped"; d=$(watchdog); t=$(now); kill -STOP $d
check "watchdog frozen: the worker ends after $(within 15 '[ -z "$(worker)" ]'; ms $t) ms" '[ -z "$(worker)" ]'
check "watchdog frozen: plain keyboard" plain; kill -CONT $d; sleep 1; halt
for place in loop hook hook-thread; do
  rm -f $home/now; echo 0 > $home/state/crashes
  FAULT="KEYRX_FAULT=hang-$place KEYRX_FAULT_WHEN=Z:$home/now" start; good "$place hangs"; w=$(worker); t=$(now); touch $home/now; xdotool key a
  check "$place hangs: ended after $(within 6 '! kill -0 $w 2> /dev/null'; ms $t) ms" '! kill -0 $w 2> /dev/null'
  rm $home/now; halt
done
rm -f $home/now; echo 0 > $home/state/crashes
FAULT="KEYRX_FAULT=hang-drivers" start; good "drivers hang"
check "a driver that does not answer: the rules work" rules; halt
# The hook that was set before gets every key after keyrx.
(cd $home && exec wine $home/trial.exe --slow-hook 900 > $home/slow.log 2>&1) & within 9 'grep -q ready $home/slow.log'
start; front; w=$(worker); for i in 1 2 3 4 5 6; do xdotool key a; done; sleep 9
check "a slow hook of another program: crashes counted: $(cat $home/state/crashes)" '[ "$(cat $home/state/crashes)" -le 1 ]'
check "and the keyboard is still used: $(mode)" '[ "$(mode)" = remapping ]'
[ "$w" = "$(worker)" ] && say "      the worker went on" || say "      the worker was started again"
grep -a "too slow\|frozen\|hangs" $home/run.log | sort | uniq -c
kill $(pgrep -f 'trial.exe --slow-hook' | tail -1); check "without it the rules are back" 'within 15 rules'; halt
FAULT="KEYRX_FAULT=panic-take KEYRX_FAULT_WHEN=Z:$home/now" start; good "crashes"; echo 0 > $home/state/crashes; touch $home/now; kill -9 $(worker)
check "crashes in a row: it stays off" 'within 20 "[ \"\$(mode)\" = pass_through ]"'; rm -f $home/now
check "crashes in a row: plain keyboard" plain
k resume > /dev/null; check "resume uses it again" 'within 3 rules'
halt
check "nothing is held at the end" '[ -z "$(held)" ]'
exit $fails
