# Sticky Keys and Filter Keys of Windows, with and without keyrx.
. "$(dirname "$0")/lib.sh"
profile vm 'X = "C"'
access() { got_now=$(desk "& $there\\trial.exe --access $1"); wish=$2; need "$1: $got_now" 'echo "$got_now" | grep -q "$wish"'; }
trap 'desk "& $there\\trial.exe --access off" > /dev/null' EXIT
sticky() { clear; keys press kbd1 shift; keys press kbd1 a; lines | cut -d' ' -f1,2 | paste -sd' ' -; }
slow() { clear; KEYRX_KEY_MS=1500 keys press kbd1 a; lines | cut -d' ' -f1,2 | paste -sd' ' -; }
quick() { clear; keys press kbd1 a; lines | wc -l; }
watch; window; access off 'sticky=0 filter=0'
access sticky 'sticky=1'; plain=$(sticky); stuck=$(down_now); echo "sticky without keyrx: $plain, then down: $stuck"
access filter 'filter=1'; plain_slow=$(slow); plain_quick=$(quick)
echo "filter without keyrx: $plain_slow; a quick press: $plain_quick events"
start vm
access off 'sticky=0 filter=0'; clear; keys press kbd1 x; need "the rules work: $(typed)" '[ "$(typed)" = "+2e -2e" ]'
access sticky 'sticky=1'; got_now=$(sticky)
check "Sticky Keys as without keyrx: $got_now" '[ "$got_now" = "$plain" ] && [ "$(down_now)" = "$stuck" ]'
access filter 'filter=1'; got_now=$(slow)
check "Filter Keys, a long press as without keyrx: $got_now" '[ "$got_now" = "$plain_slow" ]'
check "Filter Keys, a quick press as without keyrx" '[ "$(quick)" = "$plain_quick" ]'
access off 'sticky=0 filter=0'
test_ends
