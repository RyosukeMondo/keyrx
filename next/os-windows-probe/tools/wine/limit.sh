# Left alone while it measures: the time limit ends both processes.
. /tools/lib.sh
start=$(date +%s); open two-keyboards; pass_check
sleep 455; check "still there after 460 s, both processes" 'alive && measuring'; shot limit
check "ends by itself, code 11" 'gone_within 25 && [ "$(code)" = 11 ]'
say "      after $(($(date +%s) - start)) s (limit 480 s, start of Wine included)"
exit $fails
