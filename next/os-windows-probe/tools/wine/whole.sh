# The program for the PC, from start to result.
. /tools/lib.sh
open A=1
shot 1-start
begin; sleep 1; shot 2-read
loaded=$(cat /proc/$(pgrep -f "$name" | tail -1)/maps | grep -oiE '[a-z0-9_-]+\.(dll|drv)' | sort -u)
say "      loaded:" $loaded
check "no network library is loaded" '! echo "$loaded" | grep -qiE "ws2_32|wsock|wininet|winhttp|urlmon|dnsapi|iphlpapi"'
check "no socket is open to a network" '[ "$(cat /proc/net/tcp /proc/net/udp | grep -vc local_address)" = 0 ]'
sleep 5; shot 3-type-now
type_for 8; shot 4-typing; type_for 12; sleep 2; shot 5-second
sleep 5; type_for 21; sleep 2; shot 6-result
check "one result file" '[ "$(ls $dir | wc -l)" = 2 ]'
cat $dir/*.txt
stop; check "the button closes it" 'gone_within 3'
check "ends with 0" '[ "$(code)" = 0 ]'
exit $fails
