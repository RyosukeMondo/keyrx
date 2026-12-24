# From start to result, with the Windows peculiarity and two made-up keyboards.
. /tools/lib.sh
open two-keyboards,silent-hook
shot 1-start
next; sleep 1; shot 2-check
loaded=$(cat /proc/$(main_pid)/maps /proc/$(child_pid)/maps | grep -oiE '[a-z0-9_-]+\.(dll|drv)' | sort -u)
check "no network library is loaded in either process" '! echo "$loaded" | grep -qiE "ws2_32|wsock|wininet|winhttp|urlmon|dnsapi|iphlpapi"'
check "no socket is open to a network" '[ "$(cat /proc/net/tcp /proc/net/udp | grep -vc local_address)" = 0 ]'
sleep 1; type_for 1; sleep 1; shot 3-second-check; type_for 1; sleep 1; shot 4-ready
next; sleep 6; type_for 10; shot 5-typing; type_for 11; sleep 1; shot 6-second
sleep 5; type_for 21; sleep 2; shot 7-result
check "one result file" '[ "$(files)" = 1 ]'
check "the measuring process is gone" '! measuring'
check "both keyboards were counted" 'has "1番目=0 2番目=[1-9]" && has "1番目=[1-9]"'
check "with a clear sentence" '! has 少なすぎ && ! has 決められません'
cat $dir/*.txt
stop; check "the button closes it, code 0" 'gone_within 3 && [ "$(code)" = 0 ]'
exit $fails
