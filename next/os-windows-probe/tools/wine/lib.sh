# Wine, not Windows. Runs inside the container, without a network.
export DISPLAY=:7
name=keyrx-os-windows-probe.exe
dir=/home/probe/windows-probe
fails=0
say() { echo "$*"; }
check() { if eval "$2"; then say "ok    $1"; else say "WRONG $1"; fails=$((fails + 1)); fi; }
shot() { import -window root "/shots/$1.png"; }
alive() { pgrep -f "$name" > /dev/null; }
# Sets `code` to the exit code of the program as Wine gives it.
open() { (cd "$dir" && env "$@" wine "$name" > /tmp/out 2>&1; echo $? > /tmp/code) & sleep 4; }
gone_within() { for _ in $(seq "$(($1 * 10))"); do alive || { sleep .3; return 0; }; sleep .1; done; return 1; }
code() { cat /tmp/code; }
place() { eval "$(xdotool getwindowgeometry --shell "$(xdotool search --name キーボードの測定 | tail -1)")"; }
click() { place; xdotool mousemove $((X + $1)) $((Y + $2)) click 1; }
begin() { click 150 516; }
stop() { click 520 516; }
type_for() { end=$(($(date +%s) + $1)); while [ "$(date +%s)" -lt $end ]; do xdotool key --delay 40 q w e r; done; }
rm -rf /tmp/code; mkdir -p "$dir"
cp "/in/${EXE:-out/$name}" "$dir/$name"
Xvfb :7 -screen 0 1100x800x24 > /dev/null 2>&1 &
sleep 1; openbox > /dev/null 2>&1 & sleep 1
