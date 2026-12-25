# The computer sleeps while a key is held, and the key goes up meanwhile.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"
CapsLock = "LCtrl"'
start vm; watch; window
slept() { admin "@(Get-WinEvent -FilterHashtable @{LogName='System'; ProviderName='Microsoft-Windows-Kernel-Power'; Id=42} -ErrorAction SilentlyContinue).Count"; }
before=$(slept)
# Without this Windows would write the memory to the disk and switch off.
admin 'powercfg /hibernate off'
keys down kbd1 caps_lock; keys press kbd1 c; sleep .5; need "Ctrl is held" '[ "$(down_now)" = LCtrl ]'
stay "powershell -ArgumentList '-Command','Start-Sleep 3; Add-Type -AssemblyName System.Windows.Forms; [Windows.Forms.Application]::SetSuspendState(0, 1, 0)'"
sleep 15; keys up kbd1 caps_lock; sleep 5
keys press ps2 shift; within 120 is_up; sleep 5
if [ "$(slept)" = "$before" ]; then skip 'this machine cannot sleep'; fi
if is locked=yes; then keys press ps2 ctrl; type_password; fi
need "awake: $(state)" 'is locked=no'
check "nothing stays down: $(down_now)" '[ -z "$(down_now)" ]'
window; clear; keys press kbd1 a; got_now=$(typed)
check "rules are back: $got_now" '[ "$got_now" = "+30 -30" ]'
log=$(admin "Get-Content $there\\run.log" | grep 'crashed\|frozen')
check "sleep is no crash: $log" '[ -z "$log" ]'
test_ends
