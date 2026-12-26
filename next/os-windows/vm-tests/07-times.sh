# How long the hook takes, over 2,000 presses while the PC works.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"'
start vm; window
desk "Start-Process -WindowStyle Hidden powershell -ArgumentList '-Command','\$e=(Get-Date).AddSeconds(100); while((Get-Date) -lt \$e){}'"
clear
KEYRX_KEY_MS=10 keys type kbd1 "$(head -c 2000 /dev/zero | tr '\0' 'a')"
count=$(lines | wc -l); check "all arrive: $count of 4000 events" '[ "$count" = 4000 ]'
k pause > /dev/null; times=$(admin "Get-Content $there\\run.log" | grep 'hook:' | tail -1); echo "$times"
# A VM shares its processors, so a single slow one is not held against keyrx.
# Windows itself waits 1,000,000 us.
share() { echo "$times" | tr ',' '\n' | awk '/<=/ { sub(/.*<=/, ""); split($0, a, "us "); all += a[2]; if (a[1] <= 1000) good += a[2] } END { printf "%.2f", all ? 100 * good / all : 0 }'; }
longest=$(echo "$times" | sed 's/.*longest \([0-9]*\)us/\1/'); within_ms=$(share)
check "$within_ms % within 1 ms (99 are asked for)" 'awk "BEGIN { exit !($within_ms >= 99) }"'
check "the longest: $longest us (50,000 are allowed)" '[ "${longest:-999999}" -lt 50000 ]'
test_ends
