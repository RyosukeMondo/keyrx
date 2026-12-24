# A program that behaves like yamy: started before ours, then after it.
. /tools/lib.sh
cp /in/faults/examples/like_yamy.exe $dir/yamy64.exe
yamy() { (cd $dir; exec wine yamy64.exe) > /dev/null 2>&1 & sleep 3; }
yamy
# Windows makes no Raw Input for a stopped key; Wine does, so leave it out.
open no-raw; shot yamy-1-asks
kill -9 $(pgrep -f yamy64.exe); sleep 2; shot yamy-2-ended
check "it never ends the other program itself" '! grep -rqa OpenProcess $dir/$name'
yamy; sleep 1; next; sleep 1; next; sleep 3; type_for 2; sleep 9; shot yamy-3-started-before
save; sleep 1; echo "--- started before ours"; sed -n '1,30p' $dir/*.txt
check "before: the file names program and reason" 'has "ソフト: yamy" && has "Raw Inputには1つも"'
stop; stop; sleep 1; pkill -9 -f "$name"; pkill -9 -f yamy64.exe; sleep 1; rm -f $dir/*.txt
open two-keyboards; next; sleep 3; yamy; click 650 60; sleep 1; type_for 2; sleep 9; shot yamy-4-started-after
save; sleep 1; echo "--- started after ours"; sed -n '1,30p' $dir/*.txt
check "after: only keys sent again, by yamy" 'has "ほかのソフトが打ち直したキーだけ" && has "ソフト: yamy"'
exit $fails
