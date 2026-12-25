# An hour of work for processor and disk; how often is the worker started again?
#   KEYRX_LOAD_MINUTES=60
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"'
minutes=${KEYRX_LOAD_MINUTES:-60}
start vm; window; first=$(worker); need "a worker: $first" '[ -n "$first" ]'
stay "powershell -ArgumentList '-Command','\$e = (Get-Date).AddMinutes($minutes)
  1..[Environment]::ProcessorCount | ForEach-Object { Start-Job { while ((Get-Date) -lt \$using:e) { } } } | Out-Null
  \$b = New-Object byte[] 64MB
  while ((Get-Date) -lt \$e) { [IO.File]::WriteAllBytes(\"$there\\load.bin\", \$b); [IO.File]::ReadAllBytes(\"$there\\load.bin\") | Out-Null }
  Remove-Item \"$there\\load.bin\"'"
sleep 20; busy=$(admin '[int](Get-CimInstance Win32_Processor | Measure-Object LoadPercentage -Average).Average')
need "the processor is busy: $busy %" '[ "$busy" -ge 80 ]'
end=$((SECONDS + minutes * 60)); wrong=0 rounds=0
while [ $SECONDS -lt $end ]; do
  clear; keys press kbd1 a c; rounds=$((rounds + 1)); got_now=$(typed)
  [ "$got_now" = "+30 -30 +2e -2e" ] || { wrong=$((wrong + 1)); echo "round $rounds: $got_now"; }
  sleep 10
done
check "the worker was started again $(ends) times in $minutes minutes" '[ "$(ends)" = 0 ] && [ "$(worker)" = "$first" ]'
check "$wrong of $rounds rounds with wrong keys" '[ "$wrong" = 0 ] && [ "$rounds" -gt 0 ]'
test_ends
