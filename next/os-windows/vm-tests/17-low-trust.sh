# A program of low trust (a sandbox) of the same user takes the name of the pipe.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"'
start vm; name=$(admin '[IO.Directory]::GetFiles("\\.\pipe\") | Select-String keyrx-next')
need "the name: $name" '[ -n "$name" ]'; stop; sleep 1
admin "Copy-Item $there\\trial.exe $there\\trial-low.exe; icacls $there\\trial-low.exe /setintegritylevel low" > /dev/null
desk "Start-Process -WindowStyle Hidden $there\\trial-low.exe -ArgumentList '--pipe $name' -RedirectStandardOutput $there\\low.txt"
sleep 2; low=$(admin "Get-Content $there\\low.txt"); need "it has the name: $low" 'echo "$low" | grep -q "trust 0x1000"'
answer=$(k status); check "a client says nothing to it: $answer" 'echo "$answer" | grep -q "lower trust"'
start vm; got_now=$(admin "Get-Content $there\\run.log")
check "the service does not start: $got_now" 'echo "$got_now" | grep -q "another service or program uses it"'
no_trial; sleep 1; start vm; check "afterwards it does: $(mode)" '[ "$(mode)" = remapping ]'
test_ends
