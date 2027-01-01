#!/usr/bin/env bash
# Run under the same resource lock as tools/build.sh. From a clean checkout:
#   next/os-windows-tray/tools/daily.sh [profile for a fresh installation]
set -euo pipefail
root=$(cd "$(dirname "$0")/../../.." && pwd)
cd "$root"
out=$root/target/windows-out/daily
mkdir -p "$out"
(
  cd next/app
  pnpm install --frozen-lockfile
  # Only the service reads scripts. The page needs just the regular engine.
  RUSTFLAGS="--remap-path-prefix=$root=/keyrx --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$(rustc --print sysroot)=/rust" \
  CARGO_TARGET_DIR="$root/target/next" \
    wasm-pack build --release --target web --out-dir ../app/src/engine ../web --locked
  pnpm exec vite build --config view.config.ts
)
target=x86_64-pc-windows-msvc
export CARGO_TARGET_DIR="$root/target/windows-daily"
export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS="-Ctarget-feature=+crt-static \
--remap-path-prefix=$root=/keyrx --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo \
--remap-path-prefix=$(rustc --print sysroot)=/rust"
cargo xwin build -j 4 --locked --offline --release --target "$target" \
  -p keyrx-os-windows -p keyrx-os-windows-tray --features viewer --bins
made="$CARGO_TARGET_DIR/$target/release"
cp "$made/keyrx-windows.exe" "$out/keyrx.exe"
cp "$made/keyrx-background.exe" "$made/keyrx-tray.exe" "$out/"
next/os-windows-tray/tools/setup.sh "$out" "$out/keyrx-setup.exe" "${1:-}"
(cd "$out" && sha256sum keyrx-setup.exe)
