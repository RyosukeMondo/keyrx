#!/usr/bin/env bash
# Usage: lint.sh   shellcheck for the release scripts, actionlint for next.yml,
# both from pinned container images.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
need docker "the linters run in containers"

cd "$REPO"
docker run --rm --network none -v "$REPO:/repo:ro" -w /repo/scripts/release \
    --entrypoint sh koalaman/shellcheck-alpine:v0.11.0 -c 'shellcheck -x ./*.sh roundtrip/*.sh ../../next/os-linux/system/keyrx-setup linux/postinst linux/prerm linux/postrm smoke/*.sh ../uinput-tests.sh'
docker run --rm --network none -v "$REPO:/repo:ro" -w /repo \
    rhysd/actionlint:1.7.12 -color .github/workflows/next.yml
echo "lint: ok"
