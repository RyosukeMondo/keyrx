#!/usr/bin/env bash
# Runs every VM test against a pretend Windows in which keyrx does nothing
# (vm.py). Each has to say WRONG or that it was not tried. Without a VM; part
# of `cargo test` (tests/vm_scripts.rs).
#   run.sh [NN-name.sh ...]
set -u
here=$(cd "$(dirname "$0")" && pwd)
box=$(mktemp -d) || exit
trap 'rm -r "$box"' EXIT
mkdir "$box/bin"
# Nothing has to be waited for here.
printf '#!/bin/sh\n' > "$box/bin/sleep"; chmod +x "$box/bin/sleep"
[ $# -gt 0 ] || { cd "$here/.." && set -- [0-9]*.sh; }

one() { # KIND TEST
  local folder="$box/$1-$2" code
  mkdir -p "$folder/tests"
  STUB=$folder KIND=$1 WORK=$folder KEYRX_VM=$here/vm.py KEYRX_VM_PASSWORD=abc123 KEYRX_LOAD_MINUTES=0 KEYRX_STARTS=2 \
    PATH="$box/bin:$PATH" timeout 120 bash "$here/../$2" > "$folder/log" 2>&1
  code=$?
  # 1: a fault was found. 3: not tried. Anything else is no honest answer.
  case $code in
    1) grep -q '^WRONG' "$folder/log" && return ;;
    3) grep -q '^SKIP' "$folder/log" && return ;;
  esac
  echo "PASSES WITHOUT KEYRX: $2 ($1), exit $code"
  sed 's/^/    /' "$folder/log"
  touch "$box/bad"
}
export -f one; export here box
for test; do for kind in gone says idle; do printf '%s %s\n' "$kind" "$test"; done; done |
  xargs -P 4 -L 1 bash -c 'one "$0" "$1"'
[ ! -e "$box/bad" ] || exit 1
echo "$# tests: none passes without keyrx"
