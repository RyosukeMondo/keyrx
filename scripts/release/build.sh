#!/usr/bin/env bash
# Usage: build.sh linux|windows
# Builds every program of ./products and puts it in $KEYRX_BUILD_DIR/stage/TARGET.
# No home path goes into a program and the same commit gives the same bytes.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

[ $# -eq 1 ] || die "usage: build.sh linux|windows"
os=$1
triple=$(target_triple "$os")

sysroot=$(rustc --print sysroot)
cargo_home=${CARGO_HOME:-$HOME/.cargo}
# The last matching prefix wins, so the wider ones come first.
flags=(
    "--remap-path-prefix=$REPO=/keyrx"
    "--remap-path-prefix=$cargo_home=/cargo"
    "--remap-path-prefix=$sysroot=/rust"
    "--remap-path-prefix=$BUILD_DIR=/build"
)
cargo=(cargo build)
if [ "$os" = windows ]; then
    need cargo-xwin "cargo install --locked cargo-xwin --version $CARGO_XWIN_VERSION"
    cargo=(cargo xwin build)
    # crt-static: no vcruntime140.dll needed on the user's machine.
    # /Brepro: no link time in the file. /DEBUG:NONE: no PDB, whose identity
    # differs with the folder it was built in and would end up in the program.
    flags+=("-Ctarget-feature=+crt-static" "-Clink-arg=/Brepro" "-Clink-arg=/DEBUG:NONE")
fi

selection=()
while read -r package program; do
    selection+=(-p "$package" --bin "$program")
done < <(products)
[ ${#selection[@]} -gt 0 ] || die "the product list is empty"

printf -v encoded '%s\x1f' "${flags[@]}"
(
    cd "$REPO"
    export CARGO_ENCODED_RUSTFLAGS=${encoded%$'\x1f'}
    SOURCE_DATE_EPOCH=$(source_date_epoch)
    export SOURCE_DATE_EPOCH
    CARGO_TARGET_DIR=$BUILD_DIR nice -n 10 "${cargo[@]}" -j "$JOBS" \
        --release --locked --target "$triple" "${selection[@]}"
)

out=$STAGE_DIR/$os
rm -rf "$out"
mkdir -p "$out"
suffix=$(exe_suffix "$os")
while read -r _ program; do
    cp "$BUILD_DIR/$triple/release/$program$suffix" "$out/"
    sign_if_configured "$out/$program$suffix"
done < <(products)
echo "built: $out"
