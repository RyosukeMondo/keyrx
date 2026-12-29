# Windows does not call a hook for keys to a window of a process that asked for
# Raw Input. keyrx shows no window, but somebody can start it in a terminal: then
# the terminal is in front, and the rules must work there, too.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "LCtrl"'
watch
for terminal in conhost.exe cmd.exe; do
  how=$([ $terminal = conhost.exe ] && echo "'$exe'" || echo "'/c','$exe'")
  desk "Start-Process $terminal -ArgumentList $how,'run','--all-keyboards','--profiles','$there\\profiles'"
  sleep 4; use vm; watch_front=$(desk "Get-Process | Where-Object MainWindowTitle | ForEach-Object { \$_.ProcessName + ':' + \$_.MainWindowTitle }" | paste -sd, -)
  echo "note: windows: $watch_front"
  keys click 500 300; sleep 1
  keys down ps2 a; sleep .5; now=$(down_now); keys up ps2 a; sleep 1
  check "$terminal: A gives Ctrl in the window of keyrx: '$now'" '[ "$now" = LCtrl ]'
  check "$terminal: and it ends: '$(down_now)'" '[ -z "$(down_now)" ]'
  "$vm" screenshot "$work/own-window-$terminal.png" || true
  stop; sleep 1
done
test_ends
