#!/bin/sh
# Builds keyrx for Windows on Linux, with cargo-xwin.
#   build.sh           the programs for people, checked, in OUT
#   build.sh faults    the ones that break on purpose, for the trials
#   build.sh tests DIR the tests of the crate that need Windows, in DIR
# Heavy: run it through work/slow.sh.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
root=$(cd "$here/../.." && pwd)
target=x86_64-pc-windows-msvc
kind=${1:-people}
[ "$kind" = tests ] && kept=faults || kept=$kind
export CARGO_TARGET_DIR="$root/target/windows-$kept"
out=${OUT:-$root/target/windows-out/$kind}
# The C library goes into the program: a fresh PC may not have it. Paths of
# this PC stay out of it.
export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS="-Ctarget-feature=+crt-static \
--remap-path-prefix=$root=/keyrx --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo \
--remap-path-prefix=$(rustc --print sysroot)=/rust"
cd "$root"
if [ "$kind" = tests ]; then
  rm -f "$2"/*.exe
  nice -n 10 cargo xwin test -j 5 --locked --offline --release --target $target -p keyrx-os-windows \
    --features faults --no-run --message-format=json | python3 -c '
import json, shutil, sys
for line in sys.stdin:
    m = json.loads(line)
    if m.get("executable") and m["profile"]["test"]:
        shutil.copy(m["executable"], sys.argv[1])' "$2"
  exit
fi
[ "$kind" = faults ] && more="--features faults --examples" || more=
nice -n 10 cargo xwin build -j 5 --locked --offline --release --target $target -p keyrx-os-windows --bins $more
made="$CARGO_TARGET_DIR/$target/release"
mkdir -p "$out"
cp "$made/keyrx-windows.exe" "$out/keyrx.exe"
cp "$made/keyrx-background.exe" "$out/"
if [ "$kind" = faults ]; then
  cp "$made/examples/desk.exe" "$made/examples/trial.exe" "$out/"
else
  python3 "$here/tools/check_exe.py" "$out/keyrx.exe" "$out/keyrx-background.exe"
fi
(cd "$out" && sha256sum -- *.exe > sha256.txt && cat sha256.txt)
