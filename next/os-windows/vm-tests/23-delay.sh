# From the moment Windows sees a key to the moment a window gets it, with keyrx
# off and on. A VM is no real PC: only the difference says something.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"'
presses=${KEYRX_PRESSES:-400}
measure() { # NAME KEY
  no_window; stay "$there\\desk.exe -ArgumentList '--delay $got'"; sleep 1; in_front; clear
  KEYRX_KEY_MS=15 keys type kbd1 "$(head -c "$presses" /dev/zero | tr '\0' "$2")"
  lines | awk '$1 ~ /^\+/ && $5 != "" { print $5 }' | sort -n > "$work/delay.txt"
  count=$(wc -l < "$work/delay.txt"); part() { sed -n "$((count * $1 / 1000 + 1))p" "$work/delay.txt"; }
  middle=$(part 500)
  need "$1: all presses arrive: $count of $presses" '[ "$count" = "$presses" ]'
  echo "$1: half of the keys within $middle us, 95 % $(part 950) us, 99 % $(part 990) us, the longest $(tail -1 "$work/delay.txt") us"
}
measure 'keyrx off, 1' a; off=$middle
start vm
measure 'keyrx on, key without a rule' c; plain=$middle
measure 'keyrx on, key with a rule' a; ruled=$middle
stop
measure 'keyrx off, 2' a; off=$(((off + middle) / 2))
check "keyrx adds $((plain - off)) us without and $((ruled - off)) us with a rule (half of the keys)" '[ $((ruled - off)) -lt 5000 ]'
test_ends
