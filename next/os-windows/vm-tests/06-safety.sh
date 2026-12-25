# The worker is killed or frozen while it holds a key. The hook that
# Windows takes away: 12-hook-lost.sh.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"
CapsLock = "LShift"'
start vm; window
# Time from the kill to no key held, measured inside Windows.
kill_worker='$w = Get-CimInstance Win32_Process -Filter "Name='"'keyrx.exe'"'" |
  Where-Object CommandLine -match " worker"; $t = [Diagnostics.Stopwatch]::StartNew()
  Stop-Process -Force $w.ProcessId
  while (& C:\keyrx-tools\desk.exe --held) { if ($t.ElapsedMilliseconds -gt 9000) { break } }
  $t.ElapsedMilliseconds'
before=$(worker)
keys down kbd1 caps_lock; check "held: $(held)" '[ "$(held)" = LShift ]'
took=$(desk "$kill_worker" | tail -1); keys up kbd1 caps_lock
check "worker killed: released after $took ms" '[ "$took" -le 2000 ]'
sleep 2; clear; keys press kbd1 a; got_now=$(typed)
check "rules are back: $got_now" '[ "$got_now" = "+30 -30" ]'
check "another worker: $before, now $(worker)" '[[ "$(worker)" =~ ^[0-9]+$ ]] && [ "$(worker)" != "$before" ]'
stop
for place in loop hook hook-thread; do
  admin "Remove-Item $there\\now -ErrorAction SilentlyContinue" > /dev/null
  FAULT="\$env:KEYRX_FAULT = 'hang-$place'; \$env:KEYRX_FAULT_WHEN = '$there\\now';" start vm
  before=$(worker); admin "New-Item $there\\now" > /dev/null; keys press kbd1 a; sleep 2.5
  clear; keys press kbd1 c; got_now=$(typed)
  check "$place hangs: the keyboard works after 2.5 s: $got_now" '[ "$got_now" = "+2e -2e" ]'
  check "$place hung: worker $before was ended" 'log | grep -q "frozen\|hangs\|crashed" && [ "$(worker)" != "$before" ]'
  admin "Remove-Item $there\\now" > /dev/null; stop
done
check "nothing is held at the end: $(held)" '[ -z "$(held)" ]'
test_ends
