# For the tests in the Windows VM (branch with scripts/windows-vm.sh). Runs on
# the machine of the developer; keys come from outside, as from a hand.
vm=${KEYRX_VM:-$(git rev-parse --show-toplevel)/scripts/windows-vm.sh}
work=${WORK:?where build.sh faults put the programs}
there='C:\keyrx-tools'
exe="$there\\keyrx.exe"
got="$there\\got.txt"
fails=0

admin() { "$vm" run "$@" 2>&1 | tr -d '\r'; }
desk() { "$vm" run --desktop "$@" 2>&1 | tr -d '\r'; }
desk_admin() { "$vm" run --admin-desktop "$@" 2>&1 | tr -d '\r'; }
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
}
# The situation a test needs. Without it nothing after it would mean anything.
need() {
  local before=$fails
  check "situation: $1" "$2"
  [ "$fails" = "$before" ] || test_ends
}
skip() { echo "SKIP  $(basename "$0"): $1"; test_ends; }
# A program that stays, on the desktop, without waiting for it.
stay() { desk "Start-Process -WindowStyle Hidden $*"; }
# NAME: `run`, and this profile is tried and kept.
start() {
  desk "\$env:KEYRX_TIMES = 1; ${FAULT:-}
    Start-Process -WindowStyle Hidden $exe -ArgumentList 'run --all-keyboards --profiles $there\\profiles' \
      -RedirectStandardError $there\\run.log -RedirectStandardOutput $there\\run.out"
  sleep 3
  use "$1"
}
use() {
  stay "$exe -ArgumentList 'profiles use $1'"
  sleep 1
  k profiles keep > /dev/null
}
stop() { k stop > /dev/null; sleep 1; }
window() { stay "$there\\desk.exe -ArgumentList $got"; sleep 2; }
no_window() { admin 'Get-Process desk -ErrorAction SilentlyContinue | Stop-Process'; }
clear() { admin "Clear-Content $got"; }
lines() { sleep .5; admin "Get-Content $got" | tr -d '\0'; }
typed() { lines | cut -d' ' -f1 | paste -sd' '; }
held() { desk "& $there\\desk.exe --held" | sort | paste -sd' '; }
test_ends() { stop; no_window; no_trial; exit "$fails"; }
no_trial() { admin 'Get-Process trial* -ErrorAction SilentlyContinue | Stop-Process -Force' > /dev/null; }
within() { # SECONDS CONDITION
  local end=$((SECONDS + $1))
  while ! eval "$2"; do [ $SECONDS -lt $end ] || return 1; sleep 1; done
}

# Asking on the desktop opens a window there, and that would be the one in
# front. So these two write to files, which are read from outside.
watch() {
  desk_admin "Start-Process -WindowStyle Hidden $there\\trial.exe -ArgumentList '--watch $there\\state.txt'"
  stay "powershell -ArgumentList '-Command','while (1) { & $exe status 2>&1 | Out-File -Encoding utf8 $there\\status.txt; Start-Sleep 1 }'"
  sleep 3
}
state() { admin "Get-Content -Tail 1 $there\\state.txt"; }
is() { state | grep -Eq "(^| )$1( |\$)"; } # NAME=VALUE
down_now() { state | sed 's/.* held=\([^ ]*\) .*/\1/'; }
said() { sleep 2; admin "Get-Content $there\\status.txt"; }

# The password goes nowhere unless Windows itself says that the screen is
# locked or shows another session, and no window that writes keys is there.
password=${KEYRX_VM_PASSWORD:-}
type_password() {
  [ -n "$password" ] || skip 'KEYRX_VM_PASSWORD is not set'
  no_window
  if ! is locked=yes && ! is active=false && ! signed_out; then
    echo "WRONG the screen is open: the password is NOT typed"
    fails=$((fails + 1)); test_ends
  fi
  keys press ps2 esc; sleep 3
  keys type ps2 "$password" > /dev/null 2>&1
  keys press ps2 ret; sleep 5
}
signed_out() { [ "$(admin '@(Get-Process explorer -ErrorAction SilentlyContinue).Count')" = 0 ]; }
is_up() { [ "$(admin 'echo up' 2> /dev/null)" = up ]; }
restart() { # Windows signs the test user in by itself
  admin 'Restart-Computer -Force' > /dev/null || true
  sleep 20; within 300 is_up; within 120 '! signed_out'; sleep 10
}
crashes() { admin 'Get-Content $env:LOCALAPPDATA\keyrx-next\crashes'; }

admin "New-Item -Force -ItemType Directory $there\\profiles" > /dev/null
