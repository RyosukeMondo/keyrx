# For the tests in the Windows VM (branch with scripts/windows-vm.sh). Runs on
# the machine of the developer; keys come from outside, as from a hand.
vm=${KEYRX_VM:-$(git rev-parse --show-toplevel)/scripts/windows-vm.sh}
work=${WORK:?where build.sh faults put the programs}
there='C:\keyrx-tools'
exe="$there\\keyrx.exe"
got="$there\\got.txt"
fails=0 skipped=0

# PowerShell puts empty lines around what it prints. A file that was cleared while
# it is written begins with zeros, and the sed of macOS takes such a line for empty.
plain() { tr -d '\r\0' | sed '/^$/d'; }
admin() { "$vm" run "$@" 2>&1 | plain; }
desk() { "$vm" run --desktop "$@" 2>&1 | plain; }
desk_admin() { "$vm" run --admin-desktop "$@" 2>&1 | plain; }
keys() { "$vm" keys "$@"; }
k() { desk "& $exe $*"; }
check() { # WHAT CONDITION
  if eval "$2"; then echo "ok    $1"; else
    echo "WRONG $1"
    "$vm" screenshot "$work/wrong-$(basename "$0" .sh)-$fails.png" || true
    fails=$((fails + 1))
  fi
}
# Only a machine made for tests, never a PC in use.
[ "$(admin 'Test-Path C:\keyrx-test-vm')" = True ] || { echo "this is not the test VM"; exit 2; }

mode() { k --json status | grep -o '"mode":"[a-z_]*"' | cut -d'"' -f4; }
profile() { # NAME RULES
  printf 'version = 1\n[[keyboard]]\nmatch = "*"\n[keyboard.keys]\n%s\n' "$2" > "$work/$1.toml"
  "$vm" copy "$work/$1.toml" "vm:C:/keyrx-tools/profiles/"
  # The start at sign-in reads the usual folder.
  "$vm" copy "$work/$1.toml" "vm:C:/Users/tester/AppData/Roaming/keyrx-next/profiles/"
}
# The situation a test needs. Without it nothing after it would mean anything.
need() {
  local before=$fails
  check "situation: $1" "$2"
  [ "$fails" = "$before" ] || test_ends
}
# Not tried, so the test as a whole does not count as passed.
skip_part() { echo "SKIP  $(basename "$0"): $1"; skipped=1; }
skip() { skip_part "$1"; test_ends; }
# A program that stays, on the desktop, without waiting for it.
stay() { desk "Start-Process -WindowStyle Hidden $*"; }
worker() { admin '(Get-CimInstance Win32_Process -Filter "Name='"'keyrx.exe'"'" | Where-Object CommandLine -match " worker").ProcessId'; }
log() { admin "Get-Content $there\\run.log"; }
# Ends of a worker, and those that another program is to blame for.
ends() { log | grep -c 'crashed;\|frozen and is ended'; }
excused() { log | grep -c 'not counted as a crash'; }
# NAME: `run`, and this profile is tried and kept. It proves that keyrx runs.
start() {
  launch; use "$1"
  need "keyrx runs with '$wanted': process $(worker), $(mode)" '[[ "$(worker)" =~ ^[0-9]+$ ]] && [ "$(mode)" = remapping ] && in_use'
}
# The rules work, seen from a program. Every profile here has A = B.
works() { # WHEN
  window; clear; keys press kbd1 a; got_now=$(typed); no_window
  check "$1: A gives B: $got_now" '[ "$got_now" = "+30 -30" ]'
}
# Only `run`. It may be meant not to start.
launch() {
  desk "\$env:KEYRX_TIMES = 1; ${FAULT:-}
    Start-Process -WindowStyle Hidden $exe -ArgumentList 'run --all-keyboards --profiles $there\\profiles' \
      -RedirectStandardError $there\\run.log -RedirectStandardOutput $there\\run.out"
  sleep 3
}
in_use() { k --json status | grep -q "\"profile\":\"$wanted\""; }
use() {
  wanted=$1
  stay "$exe -ArgumentList 'profiles use $1'"
  # Not `in_use`: an older version with this name can be in use before the trial
  # begins. Then nothing is kept, and the older one comes back after 15 seconds.
  need "the trial of '$1' is kept" 'within 30 is_kept'
}
is_kept() { [ "$(desk "& $exe profiles keep | Out-Null; \$LASTEXITCODE" | tail -n 1)" = 0 ]; }
stop() { k stop > /dev/null; sleep 1; }
window() { stay "$there\\desk.exe -ArgumentList $got"; sleep 1; in_front; }
# Windows lets no program take the front by itself, so somebody clicks on it.
in_front() {
  keys click 300 200; sleep .5
  local front; front=$(desk "& $there\\desk.exe --front")
  need "the window that writes the keys down is in front: $front" '[ "$front" = keyrx-desk ]'
}
no_window() { admin 'Get-Process desk -ErrorAction SilentlyContinue | Stop-Process'; }
clear() { admin "Clear-Content $got"; }
lines() { sleep .5; admin "Get-Content $got" | tr -d '\0'; }
typed() { lines | cut -d' ' -f1 | paste -sd' ' -; }
held() { desk "& $there\\desk.exe --held" | sort | paste -sd' ' -; }
# A test that ends early leaves its key down, and then the next press of it is
# no news for the keyboard.
hands_off() { keys up kbd1 caps_lock shift alt ctrl; }
lamp() { desk '[Console]::CapsLock'; }
# A lamp that is on would spoil the password of the next test.
lamp_off() {
  [ "$(lamp)" = True ] || return 0
  echo "note: CapsLock is on at the end of $(basename "$0")"; keys press ps2 shift+caps_lock
}
# 0: all was tried and is right. 1: a fault. 3: something was not tried.
test_ends() {
  hands_off
  stop; lamp_off; no_window; no_watch; no_trial
  [ "$fails" = 0 ] || exit 1
  [ "$skipped" = 0 ] || exit 3
  exit 0
}
# The loop of `watch` starts keyrx.exe every second, and the trial for a real PC
# does not begin while any keyrx runs.
no_watch() {
  admin "Get-CimInstance Win32_Process -Filter \"Name='powershell.exe'\" |
    Where-Object { \$_.CommandLine -like '*while (1)*status.txt*' -and \$_.ProcessId -ne \$PID } |
    ForEach-Object { Stop-Process -Force -Id \$_.ProcessId -ErrorAction SilentlyContinue }" > /dev/null
}
no_trial() { admin 'Get-Process trial* -ErrorAction SilentlyContinue | Stop-Process -Force' > /dev/null; }
within() { # SECONDS CONDITION
  local left=$1
  while ! eval "$2"; do [ "$left" -gt 0 ] || return 1; left=$((left - 1)); sleep 1; done
}

# Asking on the desktop opens a window there, and that would be the one in
# front. So these two write to files, which are read from outside. The brackets
# matter: without them the file is empty until status has its answer.
watch() {
  no_watch
  desk_admin "Start-Process -WindowStyle Hidden $there\\trial.exe -ArgumentList '--watch $there\\state.txt'"
  stay "powershell -ArgumentList '-Command','while (1) { (& $exe status 2>&1) | Out-File -Encoding utf8 $there\\status.txt; Start-Sleep 1 }'"
  sleep 3
}
# Only what the watcher wrote in the last two seconds; else "stale", which is
# no state at all.
state() {
  admin "foreach (\$try in 1..15) {
    \$line = Get-Content $there\\state.txt -ErrorAction SilentlyContinue | Select-Object -Last 1
    \$now = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
    if (\$line -match '^at=(\d+) ' -and [Math]::Abs(\$now - [long]\$Matches[1]) -lt 2000) { return \$line }
    Start-Sleep -Milliseconds 300 }
    'stale'"
}
is() { state | grep -Eq "(^| )$1( |\$)"; } # NAME=VALUE
down_now() { state | sed 's/.* held=\([^ ]*\) .*/\1/'; }
# What status said last. It is being written when there is nothing in it.
said() {
  sleep 2
  admin "foreach (\$try in 1..5) {
    \$text = Get-Content $there\\status.txt -ErrorAction SilentlyContinue
    if (\$text) { return \$text }
    Start-Sleep -Milliseconds 300 }
    'status.txt is empty'"
}

# A password goes only to the screen where Windows asks for one: its program
# must have the screen, and no window or hook that writes keys may be there. It
# travels by standard input, so no list of processes shows it, and into no log.
password=${KEYRX_VM_PASSWORD:-}
unset KEYRX_VM_PASSWORD
sign_in_screen() { [ "$(admin "& $there\\trial.exe --sign-in-screen")" = yes ]; }
writes_keys() { [ "$(admin '@(Get-CimInstance Win32_Process | Where-Object { $_.Name -eq "desk.exe" -or $_.CommandLine -match "--raw" }).Count')" != 0 ]; }
# The screen stays locked then, and the next tests would fall over it. So they
# get a Windows that started anew.
refuse() {
  echo "WRONG $1: the password is NOT typed; $(state)"
  "$vm" screenshot "$work/wrong-$(basename "$0" .sh)-$fails.png" || true
  fails=$((fails + 1)); hands_off; restart; test_ends
}
type_password() { # [another one than that of the test user]
  local secret=${1:-$password}
  [ -n "$secret" ] || skip 'KEYRX_VM_PASSWORD is not set'
  no_window > /dev/null
  sign_in_screen || refuse "the screen does not ask for a password"
  keys press ps2 esc; sleep 3
  # The picture with the clock lies over it and swallows what is typed. It comes
  # back by Esc, or late after a hibernation.
  local try; for try in {1..20}; do
    is desktop=true || break
    keys press ps2 ctrl; sleep 2
  done
  ! is desktop=true || refuse "the picture with the clock does not go away"
  ! writes_keys || refuse "something writes keys down"
  sign_in_screen || refuse "the screen does not ask for a password any more"
  printf %s "$secret" | "$vm" keys type ps2 - > /dev/null 2>&1 ||
    refuse "windows-vm.sh does not take the text from its input (keys type KBD -)"
  keys press ps2 ret; sleep 5
}
signed_out() { [ "$(admin '@(Get-Process explorer -ErrorAction SilentlyContinue).Count')" = 0 ]; }
is_up() { [ "$(admin 'echo up' 2> /dev/null)" = up ]; }
restart() { # [COMMAND]; Windows signs the test user in by itself
  admin "${1:-Restart-Computer -Force}" > /dev/null || true
  sleep 20; within 300 is_up; within 120 '! signed_out'; sleep 10
}
crashes() { admin 'Get-Content $env:LOCALAPPDATA\keyrx-next\crashes -ErrorAction SilentlyContinue'; }

admin "New-Item -Force -ItemType Directory $there\\profiles, \$env:APPDATA\\keyrx-next\\profiles
  # A test before this one can have ended workers on purpose.
  Remove-Item \$env:LOCALAPPDATA\\keyrx-next\\crashes -ErrorAction SilentlyContinue" > /dev/null
hands_off
