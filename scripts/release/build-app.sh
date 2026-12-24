#!/usr/bin/env bash
# Usage: build-app.sh linux|windows [APP_DIR]   (default APP_DIR: next/app)
# Builds the Tauri app in the container of app.Dockerfile. A separate step from
# build.sh: the app is not yet in ./products and has no packages yet.
# APP_DIR must be inside the repository (tauri-build writes into it), its front
# end already built and its Cargo.lock committed.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
need docker "webkit2gtk lives in a container image, not on the machine"

[ $# -ge 1 ] || die "usage: build-app.sh linux|windows [APP_DIR]"
os=$1
triple=$(target_triple "$os")
app=$(cd "${2:-$REPO/next/app}" 2>/dev/null && pwd) || die "no app folder ${2:-next/app} yet"
case $app/ in "$REPO"/*) ;; *) die "$app is outside the repository" ;; esac
manifest=$app/src-tauri/Cargo.toml
[ -f "$manifest" ] || manifest=$app/Cargo.toml
[ -f "$manifest" ] || die "no Cargo.toml in $app or $app/src-tauri"

tag=keyrx-app-build:$({ cat "$RELEASE_DIR/app.Dockerfile"; echo "$RUST_VERSION $CARGO_XWIN_VERSION"; } |
    sha256sum | cut -c1-12)
docker image inspect "$tag" >/dev/null 2>&1 ||
    docker build -t "$tag" --build-arg "RUST_VERSION=$RUST_VERSION" \
        --build-arg "CARGO_XWIN_VERSION=$CARGO_XWIN_VERSION" - <"$RELEASE_DIR/app.Dockerfile" >&2

work=$BUILD_DIR/app
mkdir -p "$work/home"
flags=("--remap-path-prefix=$REPO=/keyrx" "--remap-path-prefix=$work/home=/cargo")
cargo=(cargo build)
if [ "$os" = windows ]; then
    cargo=(cargo xwin build)
    flags+=("-Ctarget-feature=+crt-static" "-Clink-arg=/Brepro" "-Clink-arg=/DEBUG:NONE")
fi
printf -v encoded '%s\x1f' "${flags[@]}"
# custom-protocol: the pages are built into the program (what `tauri build` sets).
docker run --rm --user "$(id -u):$(id -g)" \
    -e HOME="$work/home" -e CARGO_HOME="$work/home/cargo" -e XWIN_CACHE_DIR="$work/home/xwin" \
    -e CARGO_TARGET_DIR="$work/target" -e CARGO_ENCODED_RUSTFLAGS="${encoded%$'\x1f'}" \
    -e SOURCE_DATE_EPOCH="$(source_date_epoch)" \
    -v "$REPO:$REPO:ro" -v "$app:$app" -v "$work:$work" -w "$app" "$tag" \
    nice -n 10 "${cargo[@]}" -j "$JOBS" --release --locked --target "$triple" \
    --manifest-path "$manifest" --features tauri/custom-protocol
echo "app built under $work/target/$triple/release/"
