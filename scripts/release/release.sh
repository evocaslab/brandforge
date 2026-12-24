#!/usr/bin/env bash
# Cut a release: tag v<version> on a clean, pushed main after a green gate (HQ practices/releases-and-versions.md).
# Usage: scripts/release/release.sh <version> [push]
#   <version>  e.g. 1.2.0, no "v"; must equal the version in Cargo.toml
#   push       also push the tag to origin, which starts release.yml (without it the tag stays local)
# Tags are never moved or deleted: a bad release is superseded by the next patch.
set -euo pipefail

usage() {
    sed -n '3,6s/^# \{0,1\}//p' "${0}" >&2
    exit 2
}

fail() {
    echo "release: ${1}" >&2
    exit 1
}

[[ "${1:-}" == -h || "${1:-}" == --help || -z "${1:-}" ]] && usage

version="${1}"
push="${2:-}"
[[ "${push}" == "" || "${push}" == push ]] || usage
[[ "${version}" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "'${version}' is not a version like 1.2.0"
tag="v${version}"

cd "$(git rev-parse --show-toplevel)"
manifest=Cargo.toml
crate="$(sed -n 's/^version = "\([^"]*\)".*/\1/p' "${manifest}" | head -n 1)"
[[ "${crate}" == "${version}" ]] || fail "${manifest} has version ${crate}, not ${version}"
[[ -z "$(git status --porcelain)" ]] || fail "the working tree is not clean"
[[ "$(git rev-parse --abbrev-ref HEAD)" == main ]] || fail "release from main"
git fetch -q --tags origin main
[[ "$(git rev-parse HEAD)" == "$(git rev-parse FETCH_HEAD)" ]] || fail "main differs from origin/main"
git rev-parse -q --verify "refs/tags/${tag}" >/dev/null && fail "tag ${tag} already exists"
grep -Eq "^## \[${version//./\\.}\]" CHANGELOG.md || fail "CHANGELOG.md has no '## [${version}]' section"

# Gate-change: a release no longer runs `just q-check` here; it needs a recorded pass or green CI on main for HEAD.
scripts/release/gate_passed.sh || fail "no gate pass for HEAD"

git tag -a "${tag}" -m "Release ${tag}"
echo "release: created tag ${tag} on $(git rev-parse --short HEAD)"
if [[ "${push}" == push ]]; then
    git push origin "${tag}"
    echo "release: pushed ${tag}"
else
    echo "release: not pushed; run: git push origin ${tag}"
fi
