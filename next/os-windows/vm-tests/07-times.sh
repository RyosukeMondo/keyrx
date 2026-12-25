# How long the hook takes, over 2,000 presses while the PC works.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"'
start vm; window
desk "Start-Process -WindowStyle Hidden powershell -ArgumentList '-Command','\$e=(Get-Date).AddSeconds(100); while((Get-Date) -lt \$e){}'"
clear
KEYRX_KEY_MS=10 keys type kbd1 "$(head -c 2000 /dev/zero | tr '\0' 'a')"
count=$(lines | wc -l); check "all arrive: $count of 4000 events" '[ "$count" = 4000 ]'
k pause > /dev/null; times=$(admin "Get-Content $there\\run.log" | grep 'hook:' | tail -1); echo "$times"
longest=$(echo "$times" | sed 's/.*longest \([0-9]*\)us/\1/')
check "the longest: $longest us" '[ "${longest:-9999}" -lt 1000 ]'
test_ends
