#!/bin/sh
# Builds the probe for the PC and checks it.
#   build.sh           the version for the PC, copied with its text to OUT
#   build.sh faults    the version that breaks on purpose, for the Wine trial
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
root=$(cd "$here/../.." && pwd)
name=keyrx-os-windows-probe
target=x86_64-pc-windows-msvc
kind=${1:-pc}
export CARGO_TARGET_DIR="$root/target/probe-$kind"
# The C library goes into the program: a fresh PC may not have it. Paths of
# this PC stay out of it.
export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS="-Ctarget-feature=+crt-static \
--remap-path-prefix=$root=/keyrx --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo \
--remap-path-prefix=$(rustc --print sysroot)=/rust"
cd "$root"
[ "$kind" = faults ] && features="--features faults" || features=
nice -n 10 cargo xwin build -j 5 --locked --release --target $target -p $name $features
[ "$kind" = faults ] && nice -n 10 cargo xwin build -j 5 --locked --release --target $target -p $name $features --example like_yamy
exe="$CARGO_TARGET_DIR/$target/release/$name.exe"
[ "$kind" = faults ] && { dirname "$exe"; exit; }
python3 "$here/tools/check_exe.py" "$exe"
out=${OUT:-$HOME/.local/share/keyrx-rebuild/windows-probe}
mkdir -p "$out"
sum=$(sha256sum "$exe" | cut -d ' ' -f 1)
cp "$exe" "$out/$name.exe"
echo "$sum  $name.exe" > "$out/$name.exe.sha256"
sed "s/{{SHA256}}/$sum/g" "$here/使い方.md" > "$out/使い方.md"
(cd "$out" && sha256sum -c $name.exe.sha256)
