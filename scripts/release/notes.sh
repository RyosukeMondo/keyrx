#!/usr/bin/env bash
# Usage: notes.sh [SINCE]   Release notes from Conventional Commits since SINCE
# (default: the newest v* tag before HEAD). A draft to edit: CHANGELOG.md stays
# written by hand.
# shellcheck source=lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

cd "$REPO"
since=${1:-$(git describe --tags --abbrev=0 --match 'v*' HEAD^ 2>/dev/null || true)}
[ -n "$since" ] || die "no earlier v* tag (a shallow clone?); name a commit to start from"
git rev-parse -q --verify "$since^{commit}" >/dev/null || die "unknown commit '$since'"

log=$(git log --no-merges --format='%s' "$since..HEAD")
section() { # title pattern
    local lines
    lines=$(grep -E "$2" <<<"$log" | sed -E 's/^[a-z]+(\(([^)]*)\))?!?: /\2|/' |
        sed -E 's/^\|/- /; s/^([^-|][^|]*)\|/- \1: /' || true)
    [ -z "$lines" ] || printf '## %s\n\n%s\n\n' "$1" "$lines"
}

echo "# keyrx $(version)"
echo
echo "Changes since $since."
echo
section "Breaking changes" '^[a-z]+(\([^)]*\))?!: '
section "New" '^feat(\([^)]*\))?: '
section "Fixed" '^fix(\([^)]*\))?: '
section "Faster" '^perf(\([^)]*\))?: '
cat <<'TEXT'
## Files

`SHA256SUMS` lists a checksum for every file. The programs and installers are
not signed: Windows SmartScreen will say "Windows protected your PC" (More info,
then Run anyway). The source of this version is `keyrx-VERSION-source.tar.gz`.
TEXT
