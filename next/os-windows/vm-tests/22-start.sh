# The first key after a start, at any moment. As soon as `status` says
# "remapping" the rules must hold, and no press may get lost. One clock, that of
# Windows: the window writes when a key arrived, start.ps1 when status said it.
#   KEYRX_STARTS=30
. "$(dirname "$0")/lib.sh"
starts=${KEYRX_STARTS:-30}
profile vm 'A = "B"
CapsLock = "LShift"'
cat > "$work/start.ps1" <<PS
\$clock = { [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() }
\$from = & \$clock
Start-Process -WindowStyle Hidden $exe -ArgumentList 'run --all-keyboards --profiles $there\\profiles' -RedirectStandardError $there\\run.log -RedirectStandardOutput $there\\run.out
while (-not ((& $exe --json status 2>\$null) -match '"mode":"remapping"')) { if ((& \$clock) - \$from -gt 20000) { break } }
"\$from \$(& \$clock)" | Out-File -Encoding ascii $there\\said.txt
PS
"$vm" copy "$work/start.ps1" vm:C:/keyrx-tools/
# The profile that is kept is the one of the next start.
start vm; stop; window
lost=0 untrue=0 early=0
for round in $(seq "$starts"); do
  clear; admin "Remove-Item $there\\said.txt -ErrorAction SilentlyContinue" > /dev/null
  stay "powershell -ArgumentList '-ExecutionPolicy','Bypass','-File','$there\\start.ps1'"
  wait=$(awk -v r=$RANDOM 'BEGIN { printf "%.2f", r / 32767 * 5 }'); sleep "$wait"
  keys down kbd1 caps_lock; sleep .1; keys press kbd1 a; keys up kbd1 caps_lock
  within 20 '[ -n "$(admin "Get-Content $there\\said.txt -ErrorAction SilentlyContinue")" ]'
  read -r from says <<< "$(admin "Get-Content $there\\said.txt")"
  seen=$(lines)
  # The first event of each key: CapsLock itself or Shift, A itself or B.
  caps=$(echo "$seen" | grep -m1 -E '^[+-]3a |^\+2a '); letter=$(echo "$seen" | grep -m1 -E '^\+(1e|30) ')
  for key in "$caps" "$letter"; do
    read -r what _ _ at <<< "$key"
    if [ -z "$at" ]; then lost=$((lost + 1)); word='LOST'
    elif [[ $what == +2a || $what == +30 ]]; then word=remapped
    elif [ "$at" -le "${says:-0}" ]; then word='plain, before status said remapping'; early=$((early + 1))
    else word='PLAIN ALTHOUGH STATUS SAID REMAPPING'; untrue=$((untrue + 1)); fi
    echo "start $round: status after $((says - from)) ms, key after $((${at:-$from} - from)) ms: ${what:-nothing}: $word"
  done
  stay_down=$(held); [ -z "$stay_down" ] || { echo "start $round: down: $stay_down"; lost=$((lost + 1)); }
  stop
done
echo "$early keys came before the start was complete and were plain"
check "no key was lost and none stays down in $starts starts: $lost" '[ "$lost" = 0 ]'
check "status never said remapping too early: $untrue" '[ "$untrue" = 0 ]'
test_ends
