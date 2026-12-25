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
# A program that stays, on the desktop, without waiting for it.
stay() { desk "Start-Process -WindowStyle Hidden $*"; }
# NAME: `run`, and this profile is tried and kept.
start() {
  desk "\$env:KEYRX_TIMES = 1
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
lines() { sleep .5; admin "Get-Content $got"; }
typed() { lines | cut -d' ' -f1 | paste -sd' '; }
held() { desk "& $there\\desk.exe --held" | sort | paste -sd' '; }
test_ends() { stop; no_window; exit "$fails"; }

admin "New-Item -Force -ItemType Directory $there\\profiles" > /dev/null
