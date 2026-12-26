# Another user takes the screen while a key is held here. keyrx stays with its user.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"
CapsLock = "LCtrl"'
[ -n "$password" ] || skip 'KEYRX_VM_PASSWORD is not set'
second=keyrx-second
# Letters and digits that `keys type` can do; not said anywhere.
their=$(od -An -N10 -tx1 /dev/urandom | tr -d ' \n')
# With only the second one in the list, the sign-in screen asks for that one.
list='HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon\SpecialAccounts\UserList'
undo() { admin "Remove-Item '$list' -Force -ErrorAction SilentlyContinue; Remove-LocalUser $second -ErrorAction SilentlyContinue"; }
trap undo EXIT
# In a file and not in a command, which every list of processes would show.
(umask 077; cat > "$work/second.ps1" <<PS
New-LocalUser $second -Password (ConvertTo-SecureString $their -AsPlainText -Force) | Out-Null
Add-LocalGroupMember -SID S-1-5-32-545 -Member $second
New-Item -Force '$list' | Out-Null
New-ItemProperty '$list' tester -Value 0 -PropertyType DWord | Out-Null
PS
)
"$vm" copy "$work/second.ps1" "vm:C:/keyrx-tools/"; rm "$work/second.ps1"
admin "powershell -ExecutionPolicy Bypass -File $there\\second.ps1; Remove-Item $there\\second.ps1" > /dev/null 2>&1
start vm; watch; window
session=$(admin '(Get-Process explorer | Select-Object -First 1).SessionId')
keys down kbd1 caps_lock; keys press kbd1 c; sleep .5; need "Ctrl is held" '[ "$(down_now)" = LCtrl ]'
no_window; desk 'tsdiscon'; sleep 5; need "the screen is not ours" 'is active=false'
keys up kbd1 caps_lock; keys press ps2 ctrl
type_password "$their"
there_too="[ \"\$(admin '@(Get-Process explorer).Count')\" -ge 2 ]"
within 300 "$there_too" || { "$vm" screenshot "$work/second-user.png"; skip 'the second user could not be signed in by keys'; }
sleep 20; "$vm" screenshot "$work/second-user.png"
workers=$(admin '@(Get-Process keyrx).SessionId | Sort-Object -Unique')
check "keyrx runs in the session of its user only: $workers" '[ "$workers" = "$session" ]'
log=$(admin "Get-Content $there\\run.log" | grep 'crashed\|frozen')
check "it is no crash: $log" '[ -z "$log" ]'
admin "Get-Process explorer | Where-Object SessionId -ne $session | ForEach-Object { logoff \$_.SessionId }"; within 60 sign_in_screen
# The screen would go on asking for the second one: Windows starts it anew.
undo; admin 'Stop-Process -Force -Name LogonUI'; sleep 5; within 30 sign_in_screen
type_password; within 60 'is active=true'
need "back: $(state)" 'is active=true && is locked=no'
check "nothing stays down: $(down_now)" '[ -z "$(down_now)" ]'
window; clear; keys press kbd1 a; got_now=$(typed)
check "rules are back: $got_now" '[ "$got_now" = "+30 -30" ]'
test_ends
