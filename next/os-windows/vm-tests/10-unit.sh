# The tests of the crate that need Windows, above all who may have the pipe.
# The programs: tools/build.sh tests $WORK/tests
. "$(dirname "$0")/lib.sh"
"$vm" copy "$work"/tests/*.exe vm:C:/keyrx-tools/
for test in "$work"/tests/*.exe; do
  name=$(basename "$test")
  # It has no console to write to, and no tests.
  [[ $name != keyrx_background* ]] || continue
  said=$(desk "& $there\\$name"); echo "$said" | grep -E 'FAILED|panicked|^test result'
  check "${name%-*}" 'echo "$said" | grep -q "^test result: ok"'
done
need "there were tests" '[ -e "$test" ]'
test_ends
