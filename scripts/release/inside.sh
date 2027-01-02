#!/usr/bin/env bash
# Runs inside the build image (container.sh), from the copy of the repository.
#   inside.sh service PACKAGE:PROGRAM[:view]...   the Linux programs
#   inside.sh app TARGET OUT                      the window
set -euo pipefail

sysroot=$(rustc --print sysroot)

# rust_flags [EXTRA...]: the same prefixes for every program, so that no path of
# this machine is inside and every folder gives the same bytes.
rust_flags() {
    # The last matching prefix wins, so the wider ones come first: $SRC and
    # $CACHE are usually inside $BUILD.
    local flags=("--remap-path-prefix=$BUILD=/build" "--remap-path-prefix=$SRC=/keyrx"
        "--remap-path-prefix=$CACHE/home/cargo=/cargo" "--remap-path-prefix=$sysroot=/rust" "$@")
    local encoded
    printf -v encoded '%s\x1f' "${flags[@]}"
    printf '%s' "${encoded%$'\x1f'}"
}

build_service() {
    local selection=() product package program pages
    for product in "$@"; do
        IFS=: read -r package program pages <<<"$product"
        selection+=(-p "$package" --bin "$program")
        [ "$pages" != view ] || selection+=(--features "$package/viewer")
    done
    [[ " $* " != *:view\ * ]] || (build_view "$BUILD/stage/linux")
    CARGO_ENCODED_RUSTFLAGS=$(rust_flags) CARGO_TARGET_DIR=$BUILD/target-linux \
        nice -n 10 cargo build -j "$JOBS" --release --locked \
        --target x86_64-unknown-linux-gnu "${selection[@]}"
    for product in "$@"; do
        IFS=: read -r _ program _ <<<"$product"
        cp "$BUILD/target-linux/x86_64-unknown-linux-gnu/release/$program" "$BUILD/stage/linux/"
    done
}

# to_pages COMMAND...: with what pages are built of, in their folder.
to_pages() {
    cd "$SRC/next/app"
    pnpm config set store-dir "$CACHE/pnpm-store"
    pnpm install --frozen-lockfile --reporter=append-only
    CARGO_ENCODED_RUSTFLAGS=$(rust_flags --cfg 'getrandom_backend="wasm_js"') \
        CARGO_TARGET_DIR=$BUILD/target-wasm "$@"
}

# finish_pages FOLDER LIST: writes LIST, the npm packages in the built pages.
finish_pages() {
    python3 -I "$SRC/scripts/release/npm_list.py" "$PWD/$1" "$2"
    find "$1" -name '*.map' -delete
    # The program packs the pages compressed, where no later check can look.
    if grep -rqaE '/home/|/Users/|/keyrx-rebuild' "$1"; then
        grep -rlaE '/home/|/Users/|/keyrx-rebuild' "$1" >&2
        echo "error: a private path is in the pages" >&2
        exit 1
    fi
}

# The pages the window shows.
build_pages() {
    to_pages pnpm run wasm
    pnpm exec tsc --noEmit
    pnpm exec vite build --sourcemap hidden
    finish_pages dist "$1/app-npm.json"
}

# The settings page of the sign "K".
build_view() {
    to_pages wasm-pack build --release --target web --out-dir ../app/src/engine ../web --locked
    pnpm exec vite build --config view.config.ts --sourcemap hidden
    finish_pages dist-view "$1/view-npm.json"
}

build_app() {
    local triple=$1 out=$2 cargo=(cargo build) extra=() suffix=
    build_pages "$out"
    if [[ $triple == *windows* ]]; then
        cargo=(cargo xwin build)
        suffix=.exe
        extra=("-Ctarget-feature=+crt-static" "-Clink-arg=/Brepro" "-Clink-arg=/DEBUG:NONE")
    fi
    cd "$SRC/next/app/src-tauri"
    CARGO_ENCODED_RUSTFLAGS=$(rust_flags "${extra[@]}") CARGO_TARGET_DIR=$BUILD/target-app \
        nice -n 10 "${cargo[@]}" -j "$JOBS" --release --locked --target "$triple"
    cp "$BUILD/target-app/$triple/release/keyrx-app$suffix" "$out/"
    [ -n "$suffix" ] || app_depends "$out"
}

# The Debian packages the program needs, as dpkg sees it on Ubuntu 22.04.
app_depends() {
    local out=$1 tmp
    tmp=$(mktemp -d)
    mkdir "$tmp/debian"
    printf 'Source: keyrx\n\nPackage: keyrx-app\nArchitecture: amd64\n' >"$tmp/debian/control"
    (cd "$tmp" && dpkg-shlibdeps -O "$out/keyrx-app") |
        sed -n 's/^shlibs:Depends=//p' >"$out/app.depends"
    [ -s "$out/app.depends" ] || { echo "error: no dependencies found" >&2; exit 1; }
    rm -rf "$tmp"
}

what=$1
shift
case $what in
    service) build_service "$@" ;;
    app) build_app "$@" ;;
    *) echo "error: unknown step $what" >&2; exit 2 ;;
esac
