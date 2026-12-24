# The FIRST version, with the Windows peculiarity put in and two keyboards:
# must give the very file of the first run on the PC. See `first.patch`.
. /tools/lib.sh
open ""; click 150 516; sleep 6; type_for 21; sleep 6; type_for 21; sleep 7; shot first-version
stop; cat $dir/*.txt | tr -d '\r' > /tmp/got
check "the same file as on the PC" 'cmp /tmp/got /tools/first-run.txt'
exit $fails
