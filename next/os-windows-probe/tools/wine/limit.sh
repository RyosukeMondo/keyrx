# The program for the PC, left alone: on the first page, then with the clock.
. /tools/lib.sh
start=$(date +%s); open A=1
sleep 290; check "still there after 290 s" alive; shot limit
check "ends by itself, code 11" 'gone_within 20 && [ "$(code)" = 11 ]'
say "      after $(($(date +%s) - start)) s (limit 300 s, start of Wine included)"
exit $fails
