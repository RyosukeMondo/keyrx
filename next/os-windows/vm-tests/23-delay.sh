# From the moment Windows sees a key to the moment a window gets it, with keyrx
# off and on. A VM is no real PC: only the difference says something. The three
# cases take turns, because the PC below is now busy and now idle.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"'
turns=${KEYRX_TURNS:-6} presses=${KEYRX_PRESSES:-100}
rm -f "$work"/delay-*.txt
measure() { # NAME KEY
  # Its hook has to be newer than the one of keyrx, so it starts each time.
  no_window; stay "$there\\desk.exe -ArgumentList '--delay $got'"; sleep 1; in_front > /dev/null; clear
  KEYRX_KEY_MS=15 keys type kbd1 "$(head -c "$presses" /dev/zero | tr '\0' "$2")"
  lines | awk '$1 ~ /^\+/ && $5 != "" { print $5 }' >> "$work/delay-$1.txt"
}
part() { sort -n "$work/delay-$1.txt" | awk -v p="$2" '{ v[NR] = $1 } END { i = int(NR * p / 1000) + 1; if (i > NR) i = NR; print v[i] + 0 }'; }
start vm
for _ in $(seq "$turns"); do
  k resume > /dev/null; within 5 '[ "$(mode)" = remapping ]'
  measure rule a; measure plain c
  k pause > /dev/null; within 5 '[ "$(mode)" != remapping ]'
  measure off a
done
for name in off plain rule; do
  count=$(wc -l < "$work/delay-$name.txt")
  need "$name: all presses arrive: $count" '[ "$count" = $((turns * presses)) ]'
  echo "$name: half of the keys within $(part $name 500) us, 90 % $(part $name 900) us, 99 % $(part $name 990) us, the longest $(part $name 1000) us"
done
off=$(part off 500) plain=$(part plain 500) ruled=$(part rule 500)
check "keyrx adds $((plain - off)) us without and $((ruled - off)) us with a rule (half of the keys)" '[ $((ruled - off)) -lt 5000 ] && [ $((plain - off)) -lt 5000 ]'
test_ends
