#!/usr/bin/env bash
# Sourced after lib.sh. Runs a command in the tools container, without network,
# as the calling user. Folders given in IN_TOOLS_MOUNTS appear at the same path.

tools_image() {
    local tag
    tag=keyrx-release-tools:$(sha256sum "$RELEASE_DIR/tools.Dockerfile" | cut -c1-12)
    if ! docker image inspect "$tag" >/dev/null 2>&1; then
        need docker "the packages are built and checked in a container"
        docker build -q -t "$tag" - <"$RELEASE_DIR/tools.Dockerfile" >&2 || die "cannot build $tag"
    fi
    echo "$tag"
}

# in_tools DIR... -- COMMAND...
in_tools() {
    local image mounts=()
    while [ "$1" != -- ]; do mounts+=(-v "$1:$1"); shift; done
    shift
    image=$(tools_image)
    docker run --rm --network none --user "$(id -u):$(id -g)" \
        -e HOME=/tmp -e SOURCE_DATE_EPOCH "${mounts[@]}" "$image" "$@"
}
