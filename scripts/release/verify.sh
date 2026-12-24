#!/usr/bin/env bash
# Usage: verify.sh fmt|clippy|test|all [linux|windows]   (default: linux)
# The gate of the next/* crates.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

step=${1:-all}
os=${2:-linux}
list=$("$RELEASE_DIR/next-packages.sh" "$os" | tr -d '\r')
mapfile -t packages <<<"$list"
[ ${#packages[@]} -ge 2 ] || die "no packages to verify"
cd "$REPO"

run_fmt() { cargo fmt "${packages[@]}" -- --check; }
run_clippy() { nice -n 10 cargo clippy -j "$JOBS" --locked "${packages[@]}" --all-targets -- -D warnings; }
run_test() { nice -n 10 cargo test -j "$JOBS" --locked "${packages[@]}"; }

case $step in
    fmt | clippy | test) "run_$step" ;;
    all) run_fmt && run_clippy && run_test ;;
    *) die "unknown step '$step'" ;;
esac
