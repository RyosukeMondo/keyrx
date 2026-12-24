# Each missing view must be named. First argument of `why`: the faults.
. /tools/lib.sh
why() { # name, faults, sentence that must be in the record
  open "$2"; next; sleep 3; type_for 2; sleep 9; shot "why-$1"
  save; sleep 1; shot "why-$1-saved"
  check "$1: says why" "has '$3'"; grep -h '確認・1' $dir/*.txt
  stop; stop; sleep 1; pkill -9 -f "$name"; sleep 1; rm -f $dir/*.txt
}
why first-shape two-keyboards,silent-hook,one-process 'hookが一度も呼ばれませんでした'
why no-raw no-raw 'Raw Inputには1つも届きませんでした'
# Our own hook refuses nothing here; the same keyboard twice:
open ""; next; sleep 2; type_for 1; sleep 1; type_for 2; sleep 9; shot why-same-keyboard
save; sleep 1; check "the same keyboard twice is not taken for two" 'has "確認・2" && [ -n "$(child_pid)" ]'
next; sleep 2; shot why-again; type_for 1; sleep 1; shot why-again-ok
check "a second try works without a new start" 'measuring'
stop; stop; check "closed" 'gone_within 3'; rm -f $dir/*.txt
exit $fails
