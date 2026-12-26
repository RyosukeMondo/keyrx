# Start at sign-in, other remappers, removal without a trace.
. "$(dirname "$0")/lib.sh"
run_key='HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
profile vm 'A = "B"'
check "off at first" 'k autostart | grep -qi "not\|off"'
k autostart on; check "on" 'desk "(Get-ItemProperty $run_key).keyrx" | grep -q keyrx-background.exe'
restart; sleep 10
check "it runs after a sign-in: $(mode)" '[ -n "$(mode)" ]'
"$vm" screenshot "$work/after-sign-in.png"
# A program with the name of another remapper; it does nothing.
admin "Copy-Item C:\\Windows\\System32\\timeout.exe $there\\kanata.exe" > /dev/null
use vm; desk "Start-Process -WindowStyle Minimized $there\\kanata.exe -ArgumentList '/t 60 /nobreak'"; sleep 4
check "it stands by: $(mode)" '[ "$(mode)" = standing_by ]'
k resume > /dev/null; check "use it anyway: $(mode)" '[ "$(mode)" = remapping ]'
check "the other one still runs" 'admin "(Get-Process kanata).Count" | grep -q 1'
admin 'Stop-Process -Force -Name kanata -ErrorAction SilentlyContinue'
k autostart off
check "off again" '[ -z "$(desk "(Get-ItemProperty $run_key).keyrx")" ]'
works 'at the end'
test_ends
