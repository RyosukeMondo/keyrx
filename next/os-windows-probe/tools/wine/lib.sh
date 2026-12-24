# Wine, not Windows. Runs inside the container, without a network.
export DISPLAY=:7
name=keyrx-os-windows-probe.exe
dir=/home/probe/windows-probe
fails=0
say() { echo "$*"; }
check() { if eval "$2"; then say "ok    $1"; else say "WRONG $1"; shot "wrong-$fails-$$"; fails=$((fails + 1)); fi; }
shot() { import -window root "/shots/$1.png"; }
# The process with the window, and the measuring one.
main_pid() { pgrep -af "$name" | grep -v -e --measure -e start.exe | tail -1 | cut -d ' ' -f 1; }
child_pid() { pgrep -f -- --measure | tail -1; }
alive() { pgrep -f "$name" > /dev/null; }
measuring() { [ -n "$(child_pid)" ]; }
# Sets `code` to the exit code of the program as Wine gives it.
open() { rm -f /tmp/code; (cd "$dir" && env KEYRX_PROBE_FAULT="$1" wine "$name" > /tmp/out 2>&1; echo $? > /tmp/code) & sleep 4; }
gone_within() { for _ in $(seq "$(($1 * 10))"); do alive || { sleep .3; return 0; }; sleep .1; done; return 1; }
code() { cat /tmp/code 2> /dev/null; }
place() { eval "$(xdotool getwindowgeometry --shell "$(xdotool search --name キーボードの測定 | tail -1)")"; }
click() { place; xdotool mousemove $((X + $1)) $((Y + $2)) click 1; }
next() { click 150 516; }
save() { click 370 516; }
stop() { click 600 516; }
type_for() { end=$(($(date +%s) + $1)); while [ "$(date +%s)" -lt $end ]; do xdotool key --delay 40 q w e r; done; }
# From the first page until the button for the measurement.
pass_check() { next; sleep 2; type_for 1; sleep 1; type_for 1; sleep 1; }
files() { ls $dir | grep -c txt; }
has() { cat $dir/*.txt 2> /dev/null | grep -q "$1"; }
mkdir -p "$dir"
cp "/in/${EXE:-pc}/$name" "$dir/$name"
Xvfb :7 -screen 0 1100x800x24 > /dev/null 2>&1 &
sleep 1; openbox > /dev/null 2>&1 & sleep 1
