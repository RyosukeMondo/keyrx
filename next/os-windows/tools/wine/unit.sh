# The tests of the crate that need Windows. Wine 10 gives the name of a pipe
# twice, against FILE_FLAG_FIRST_PIPE_INSTANCE; vm-tests/10-unit.sh runs that one.
. /tools/lib.sh
for test in /in/tests/*.exe; do
  wine "$test" --test-threads 4 --skip the_name_is_taken_once 2>&1 | tr -d '\r' | grep -E '^test |panicked|^test result' > $home/unit.log
  cat $home/unit.log | grep -E 'FAILED|panicked|result'
  check "$(basename "$test" | cut -d- -f1)" 'grep -q "^test result: ok" $home/unit.log'
done
exit $fails
