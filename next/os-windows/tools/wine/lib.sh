# Wine, not Windows. Runs inside the container, without a network.
export DISPLAY=:7 WINEPREFIX=/home/probe/.wine WINEDEBUG=-all LANG=C.UTF-8
home=/home/probe/t
exe=$home/keyrx.exe
got=$home/got.txt
export KEYRX_PROFILES="Z:$home/profiles" KEYRX_STATE="Z:$home/state"
fails=0
say() { echo "$*"; }
shot() { import -window root "/shots/$1.png" 2> /dev/null; }
check() {
  if eval "$2"; then say "ok    $1"; else
    say "WRONG $1"; shot "wrong-$fails-$$"; tail -5 $home/run.log | tr -d '\0' | sed 's/^/      log: /'
    tr -d '\0' < $got | tail -12 | sed 's/^/      got: /'; fails=$((fails + 1))
  fi
}
within() { # SECONDS CONDITION
  end=$(($(date +%s%N) + $1 * 1000000000))
  while ! eval "$2"; do [ "$(date +%s%N)" -lt $end ] || return 1; sleep .02; done
}
# What a program says, by a file: the first program starts others of Wine that
# stay, and those would keep a pipe open for ever.
said() { out=$(mktemp); timeout 40 wine "$@" > $out 2>&1; tr -d '\r' < $out; rm $out; }
k() { said $exe "$@"; }
worker() { pgrep -f 'keyrx.exe worker' | tail -1; }
watchdog() { pgrep -f 'keyrx.exe run' | grep -v "^$$\$" | tail -1; }
status() { k --json status; }
mode() { status | grep -o '"mode":"[a-z_]*"' | cut -d'"' -f4; }
# `run` with options, in the background; its messages are in run.log.
start() { (cd $home && exec env $FAULT wine $exe run --all-keyboards "$@" > $home/run.log 2>&1) & within 15 '[ -n "$(mode)" ]'; }
profile() { printf 'version = 1\n[[keyboard]]\nmatch = "*"\n[keyboard.keys]\n%s\n' "$2" > "$home/profiles/$1.toml"; }
use() { timeout 40 wine $exe profiles use "$1" > $home/use.log 2>&1 & within 10 'grep -q "in use for" $home/use.log'; k profiles keep > /dev/null; sleep .3; }
# The window that writes down what programs get.
desk() { (cd $home && exec wine $home/desk.exe "$got" > /dev/null 2>&1) & within 10 '[ -n "$(xdotool search --name keyrx-desk)" ]'; sleep 1; front; }
# It waits for ever if the window is in front already. Windows made later may
# have the same name.
front() { timeout 3 xdotool windowactivate --sync "$(xdotool search --name keyrx-desk | sort -n | head -1)"; sleep .5; }
clear() { : > $got; }
typed() { tr -d '\r\0' < $got | cut -d' ' -f1 | tr '\n' ' ' | sed 's/ $//'; }
held() { said $home/desk.exe --held | sort | tr '\n' ' ' | sed 's/ $//'; }
# Asked while a worker starts, nobody would hear it.
halt() { within 10 '[ -n "$(mode)" ]'; k stop > /dev/null; within 6 '[ -z "$(watchdog)" ]' || say "WRONG it does not stop"; }
mkdir -p $home/profiles $home/state
cp /in/*.exe $home/
Xvfb :7 -screen 0 1000x700x24 > /dev/null 2>&1 &
sleep 1; openbox > /dev/null 2>&1 & sleep 1
