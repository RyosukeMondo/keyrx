#!/usr/bin/env bash
# Usage: verify.sh fmt|clippy|test|all [linux|windows|macos]   (default: linux)
# The gate of the next/* crates.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

step=${1:-all}
os=${2:-linux}
list=$("$RELEASE_DIR/next-packages.sh" "$os" | tr -d '\r')
# Not "mapfile": the bash of macOS is too old for it.
packages=()
while IFS= read -r word; do packages+=("$word"); done <<<"$list"
[ ${#packages[@]} -ge 2 ] || die "no packages to verify"
cd "$REPO"

run_fmt() { cargo fmt "${packages[@]}" -- --check; }
run_clippy() { nice -n 10 cargo clippy -j "$JOBS" --locked "${packages[@]}" --all-targets -- -D warnings; }
run_test() { nice -n 10 cargo test -j "$JOBS" --locked --no-fail-fast "${packages[@]}"; }

case $step in
    fmt | clippy | test) "run_$step" ;;
    all) run_fmt && run_clippy && run_test ;;
    *) die "unknown step '$step'" ;;
esac
