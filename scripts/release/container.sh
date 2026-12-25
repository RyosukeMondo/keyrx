#!/usr/bin/env bash
# Sourced after lib.sh. The build image and how to run a step in it.
#
# The container sees only $BUILD_DIR (and the download caches in $CACHE_DIR):
# it builds from a copy of the repository's files, so nothing is written into
# the checkout. Inside, they are always /build and /cache: cargo derives names
# from the paths of crates outside their workspace, as the app's are, and the
# same commit gave another program in another folder.

CACHE_DIR=${KEYRX_CACHE_DIR:-$BUILD_DIR/cache}
SRC_DIR=$BUILD_DIR/src

build_image() {
    local tag args=()
    for v in RUST_VERSION CARGO_XWIN_VERSION WASM_PACK_VERSION NODE_VERSION NODE_SHA256 \
        PNPM_VERSION; do
        args+=(--build-arg "$v=${!v}")
    done
    tag=keyrx-build:$({ cat "$RELEASE_DIR/build.Dockerfile"; echo "${args[*]}"; } |
        sha256sum | cut -c1-12)
    if ! docker image inspect "$tag" >/dev/null 2>&1; then
        need docker "the Linux programs are built in a container"
        docker build -t "$tag" "${args[@]}" - <"$RELEASE_DIR/build.Dockerfile" >&2 ||
            die "cannot build $tag"
    fi
    echo "$tag"
}

# Tracked files and new ones that are not ignored, as they are in the tree now.
# Times are kept, so cargo does not build again what did not change.
sync_source() {
    rm -rf "$SRC_DIR"
    mkdir -p "$SRC_DIR"
    # The single quotes are for the inner shell.
    # shellcheck disable=SC2016
    (cd "$REPO" && git ls-files -z --cached --others --exclude-standard |
        xargs -0 -r sh -c 'for f; do [ -e "$f" ] && printf "%s\0" "$f"; done' sh |
        xargs -0 -r cp -P --preserve=timestamps,mode --parents -t "$SRC_DIR")
}

# in_build COMMAND...: in the image, as the calling user, with network for the
# downloads that Cargo.lock and pnpm-lock.yaml name.
in_build() {
    local image
    image=$(build_image)
    mkdir -p "$CACHE_DIR/home"
    docker run --rm --init --user "$(id -u):$(id -g)" \
        -e HOME=/cache/home -e CARGO_HOME=/cache/home/cargo -e XWIN_CACHE_DIR=/cache/home/xwin \
        -e SOURCE_DATE_EPOCH="$(source_date_epoch)" -e CONST_RANDOM_SEED="$(commit)" \
        -e SRC=/build/src -e BUILD=/build -e CACHE=/cache -e JOBS="$JOBS" \
        -v "$BUILD_DIR:/build" -v "$CACHE_DIR:/cache" -w /build/src \
        "$image" "$@"
}
