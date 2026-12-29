# Rules for one program: by the name of its file, without .exe.
# Windows sends no event for the click that brings `trial-other` to the front.
. "$(dirname "$0")/lib.sh"
profile vm 'C = "D"
[[keyboard.when]]
app = "desk"
[keyboard.when.keys]
A = "B"'
other="$there\\other.txt"
admin "Copy-Item -Force $there\\desk.exe $there\\trial-other.exe" > /dev/null
start vm; window
clear; keys press kbd1 a c; got_now=$(typed)
check "in the program of the rule: $got_now" '[ "$got_now" = "+30 -30 +20 -20" ]'
for round in 1 2 3; do
  # The same window from a program of another name, over the first one.
  stay "$there\\trial-other.exe -ArgumentList $other"; sleep 1; in_front
  admin "Clear-Content $other"; keys press kbd1 a c
  got_now=$(admin "Get-Content $other" | tr -d '\0' | cut -d' ' -f1 | paste -sd' ' -)
  check "round $round, in another program: $got_now" '[ "$got_now" = "+1e -1e +20 -20" ]'
  # The first key after the change: nothing waits for the news.
  no_trial; in_front; clear; keys press kbd1 a c; got_now=$(typed)
  check "round $round, back in the first: $got_now" '[ "$got_now" = "+30 -30 +20 -20" ]'
done
check "status has nothing to complain about" '! k status | grep -qi "not known"'
desk "Start-Process -WindowStyle Hidden $exe -ArgumentList 'apps --show' -RedirectStandardOutput $there\\names.txt"
sleep 1; desk 'Start-Process calc.exe'; sleep 8
# Windows puts it anywhere, often behind the others: a click on its last button.
place=$(desk 'Add-Type -Name W -Namespace K -MemberDefinition "[DllImport(`"user32.dll`")] public static extern bool GetWindowRect(System.IntPtr w, int[] r);"
  $r = New-Object int[] 4; $w = (Get-Process ApplicationFrameHost).MainWindowHandle
  if ([K.W]::GetWindowRect($w, $r)) { "$($r[2] - 40) $($r[3] - 40)" }')
need "the calculator is there: $place" '[[ "$place" =~ ^[0-9]+\ [0-9]+$ ]]'
keys click $place; sleep 2
names=$(admin "Get-Content $there\\names.txt" | paste -sd' ' -); echo "names: $names"
check "a program of the store has its own name" 'echo "$names" | grep -qi calc && ! echo "$names" | grep -qi framehost'
admin 'Get-Process Calc* -ErrorAction SilentlyContinue | Stop-Process -Force; Get-Process keyrx | Stop-Process -Force' > /dev/null
test_ends
