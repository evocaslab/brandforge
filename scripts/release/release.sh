#!/usr/bin/env bash
# Cut a release: checks, the gate, then an annotated tag vX.Y.Z (HQ practices/releases-and-versions.md).
# Usage: scripts/release/release.sh <version> [push]
#   <version>  e.g. 0.3.0, no "v"; must equal the version in crates/brandforge/Cargo.toml
#   push       also push the tag to origin, which starts release.yml (without it the tag stays local)
# Fails on: a dirty tree, a branch other than main, HEAD other than origin/main, an existing tag, another crate
# version, no "## [<version>]" section in CHANGELOG.md, a red gate. Tags are never moved or deleted.
set -euo pipefail

usage() {
    sed -n '3,7s/^# \{0,1\}//p' "${0}" >&2
    exit 2
}

fail() {
    echo "release: $*" >&2
    exit 1
}

[[ $# -ge 1 && $# -le 2 && "${1}" != -h && "${1}" != --help ]] || usage
version="${1}"
push="${2:-}"
[[ "${push}" == "" || "${push}" == push ]] || usage
[[ "${version}" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "'${version}' is not a version like 1.2.3"
tag="v${version}"

cd "$(git rev-parse --show-toplevel)"
status="$(git status --porcelain)"
[[ -z "${status}" ]] || fail "the working tree is not clean"
branch="$(git rev-parse --abbrev-ref HEAD)"
[[ "${branch}" == main ]] || fail "on ${branch}, release from main"
git fetch -q origin main
head="$(git rev-parse HEAD)"
remote="$(git rev-parse FETCH_HEAD)"
[[ "${head}" == "${remote}" ]] || fail "HEAD is not origin/main"
if git rev-parse -q --verify "refs/tags/${tag}" >/dev/null; then
    fail "tag ${tag} already exists"
fi
manifest="$(sed -n 's/^version = "\([^"]*\)".*/\1/p' crates/brandforge/Cargo.toml | head -n 1)"
[[ "${manifest}" == "${version}" ]] || fail "crates/brandforge/Cargo.toml says ${manifest}, not ${version}"
grep -Eq "^## \[${version//./\\.}\]" CHANGELOG.md || fail "CHANGELOG.md has no '## [${version}]' section"

just q-check

git tag -a "${tag}" -m "Release ${tag}"
echo "release: created tag ${tag} on $(git rev-parse --short HEAD)"
if [[ "${push}" == push ]]; then
    git push origin "${tag}"
    echo "release: pushed ${tag}"
else
    echo "release: not pushed; to publish: git push origin ${tag}"
fi
