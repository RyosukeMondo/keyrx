# The tests of the crate that need Windows.
. /tools/lib.sh
for test in /in/tests/*.exe; do
  wine "$test" --test-threads 4 2>&1 | tr -d '\r' | grep -E '^test |panicked|^test result' > $home/unit.log
  cat $home/unit.log | grep -E 'FAILED|panicked|result'
  check "$(basename "$test" | cut -d- -f1)" 'grep -q "^test result: ok" $home/unit.log'
done
exit $fails
