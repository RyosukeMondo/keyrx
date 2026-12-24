#!/usr/bin/env bash
# Usage: release-draft.sh --make-draft
# Makes a DRAFT release on GitHub from the finished files. Nobody sees a draft
# until the owner publishes it. Run by the workflow when started by hand.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

[ "${1:-}" = --make-draft ] || die "usage: release-draft.sh --make-draft"
need gh "the GitHub CLI"
"$RELEASE_DIR/check.sh" "$DIST_DIR"
ver=$(version)
if gh release view "v$ver" >/dev/null 2>&1; then
    die "a release v$ver exists already; raise the version in Cargo.toml"
fi
notes=$(mktemp)
trap 'rm -f "$notes"' EXIT
"$RELEASE_DIR/notes.sh" >"$notes"
gh release create "v$ver" --draft --target "$(commit)" --title "keyrx $ver" \
    --notes-file "$notes" "$DIST_DIR"/*
