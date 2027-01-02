#!/usr/bin/env bash
# Usage: build.sh linux|windows
# Builds every program of ./products for a system and puts it in
# $KEYRX_BUILD_DIR/stage/SYSTEM. No home path goes into a program and the same
# commit gives the same bytes. Linux is built in a container (old glibc),
# Windows on this machine with cargo-xwin.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
# shellcheck source=container.sh
source "$RELEASE_DIR/container.sh"

[ $# -eq 1 ] || die "usage: build.sh linux|windows"
os=$1
target_triple "$os" >/dev/null
out=$STAGE_DIR/$os
rm -rf "$out"
mkdir -p "$out"

build_windows() {
    need cargo-xwin "cargo install --locked cargo-xwin --version $CARGO_XWIN_VERSION"
    local sysroot cargo_home selection=() flags encoded package program
    sysroot=$(rustc --print sysroot)
    cargo_home=${CARGO_HOME:-$HOME/.cargo}
    # The last matching prefix wins, so the wider ones come first.
    # crt-static: no vcruntime140.dll needed on the user's machine. /Brepro: no
    # link time in the file. /DEBUG:NONE: no PDB, whose identity differs with
    # the folder it was built in and would end up in the program.
    flags=(
        "--remap-path-prefix=$REPO=/keyrx"
        "--remap-path-prefix=$cargo_home=/cargo"
        "--remap-path-prefix=$sysroot=/rust"
        "--remap-path-prefix=$BUILD_DIR=/build"
        "-Ctarget-feature=+crt-static" "-Clink-arg=/Brepro" "-Clink-arg=/DEBUG:NONE"
    )
    while read -r package program _; do
        selection+=(-p "$package" --bin "$program")
    done < <(product_lines windows service)
    [ ${#selection[@]} -gt 0 ] || die "no product for Windows"
    printf -v encoded '%s\x1f' "${flags[@]}"
    (
        cd "$REPO"
        export CARGO_ENCODED_RUSTFLAGS=${encoded%$'\x1f'}
        SOURCE_DATE_EPOCH=$(source_date_epoch)
        # rhai's hashing takes random numbers at build time unless it is told.
        CONST_RANDOM_SEED=$(commit)
        export SOURCE_DATE_EPOCH CONST_RANDOM_SEED
        CARGO_TARGET_DIR=$BUILD_DIR nice -n 10 cargo xwin build -j "$JOBS" \
            --release --locked --target "$WINDOWS_TARGET" "${selection[@]}"
    )
    while read -r _ program _; do
        cp "$BUILD_DIR/$WINDOWS_TARGET/release/$program.exe" "$out/"
        sign_if_configured "$out/$program.exe"
    done < <(product_lines windows service)
}

if [ "$os" = windows ]; then
    build_windows
else
    sync_source
    selection=()
    while read -r package program _ _ pages; do
        selection+=("$package:$program${pages:+:$pages}")
    done < <(product_lines linux service)
    [ ${#selection[@]} -gt 0 ] || die "no product for Linux"
    in_build bash /build/src/scripts/release/inside.sh service "${selection[@]}"
    while read -r _ program _; do
        sign_if_configured "$out/$program"
    done < <(product_lines linux service)
    if [ -n "$(product_lines linux app)" ]; then "$RELEASE_DIR/build-app.sh" linux; fi
fi
echo "built: $out"
