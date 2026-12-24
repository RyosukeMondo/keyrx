# The very program for the PC. Wine has one keyboard, so the second check must
# say so.
. /tools/lib.sh
open two-keyboards,panic-window,one-process
check "the faults of the trials are not in it" alive
next; sleep 2; type_for 1; sleep 1; type_for 2; sleep 9; shot pc-same-keyboard
check "both processes run" 'measuring && [ -n "$(main_pid)" ]'
check "nothing is saved without the button" '[ "$(files)" = 0 ]'
save; sleep 1; shot pc-saved; check "the record is saved" '[ "$(files)" = 1 ]'
stop; sleep 1; shot pc-stopped; stop
check "closes, code 0" 'gone_within 3 && [ "$(code)" = 0 ]'
cat $dir/*.txt
exit $fails
