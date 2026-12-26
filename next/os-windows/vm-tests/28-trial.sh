# The trial for a real PC as its user has it: start.cmd, keys, stop.cmd, and the
# end by itself. The folder comes from tools/trial/pack.sh, with programs for people.
#   TRIAL=.../keyrx-trial
. "$(dirname "$0")/lib.sh"
[ -e "${TRIAL:-/none}/start.cmd" ] || skip 'TRIAL does not name the folder of the trial'
desktop='C:\Users\tester\Desktop' home='C:\Users\tester\AppData\Local\keyrx-trial'
own="$home\\keyrx.exe --profiles $home\\profiles --state $home\\state"
# A run that was cut off leaves its trial behind.
admin "Get-Process cmd -ErrorAction SilentlyContinue | Stop-Process -Force
  Get-Process keyrx* | Stop-Process -Force; Start-Sleep 1
  Remove-Item -Recurse -Force $home, $desktop\\keyrx-trial -ErrorAction SilentlyContinue" > /dev/null
need "nothing is left of an earlier trial" '[ "$(admin "Test-Path $home")" = False ]'
"$vm" copy "$TRIAL" vm:C:/Users/tester/Desktop/
trial_mode() { desk "& $own --json status" | grep -o '"mode":"[a-z_]*"' | cut -d'"' -f4; }
# A double click: a window of its own that waits for a key at the end.
open_it() { desk "Start-Process $desktop\\keyrx-trial\\$1.cmd"; }
asked() { desk "& $own --json status" | grep -q '"on_trial":true'; }
begin() {
  open_it start; need "it asks whether to keep the rules" 'within 40 asked'
  # To look at: the question has to be there before the answer.
  "$vm" screenshot "$work/28-trial-$1-asks.png"
  keys press ps2 y ret; need "and they stay" 'within 10 "[ \"\$(trial_mode)\" = remapping ] && ! asked"'
  "$vm" screenshot "$work/28-trial-$1.png"
}
gone() { [ "$(admin 'Get-Process keyrx* -ErrorAction SilentlyContinue' | wc -l)" = 0 ]; }
types_as() { want=$3; clear; keys play kbd1 $2 > /dev/null; got_now=$(typed); check "$1: $got_now" '[ "$got_now" = "$want" ]'; }

begin kept; window
types_as 'CapsLock is Esc' '+caps_lock 40 -caps_lock' '+01 -01'
types_as 'CapsLock held is Ctrl' '+caps_lock 400 +a 40 -a 40 -caps_lock' '+1d +1e -1e -1d'
types_as 'Space' '+spc 40 -spc' '+39 -39'
types_as 'Space held is Shift' '+spc 400 +a 40 -a 40 -spc' '+2a +1e -1e -2a'
no_window; open_it status; sleep 6; keys press ps2 ret
said=$(admin "Get-Content -Encoding UTF8 $desktop\\keyrx-trial\\result.txt"); echo "$said" | sed 's/^/      /'
check "status.cmd wrote result.txt" 'grep -q trial <<< "$said"'
open_it stop; check "stop.cmd: no program is left" 'within 20 gone'
check "and no folder" 'within 10 "[ \"\$(admin \"Test-Path \$home\")\" = False ]"'
"$vm" screenshot "$work/28-trial-stopped.png"; keys press ps2 ret
window; types_as 'after it' '+a 40 -a' '+1e -1e'; types_as 'a long Space is a space' '+spc 400 -spc' '+39 -39'; no_window

# Nobody stops it, and its window is closed.
admin "(Get-Content -Raw -Encoding UTF8 $desktop\\keyrx-trial\\trial.ps1).Replace('Seconds = 600', 'Seconds = 45') |
  Set-Content -Encoding UTF8 $desktop\\keyrx-trial\\trial.ps1"
begin again; admin 'Get-Process cmd -ErrorAction SilentlyContinue | Stop-Process -Force'
sleep 3; check "it goes on without its window" '[ "$(trial_mode)" = remapping ]'
check "it ends by itself" 'within 60 gone'
window; types_as 'then' '+a 40 -a' '+1e -1e'; no_window
open_it start; sleep 5; check "a second start asks for stop.cmd first" gone; keys press ps2 ret
open_it stop; check "stop.cmd takes the rest away" 'within 20 "[ \"\$(admin \"Test-Path \$home\")\" = False ]"'; keys press ps2 ret
admin "Remove-Item -Recurse -Force $desktop\\keyrx-trial"
test_ends
