# Release: a tag vX.Y.Z starts .github/workflows/release.yml.

# Checks and the gate, then tag v<version> on main; the tag stays local unless `push` is given
[group('release')]
[positional-arguments]
release version *push:
    scripts/release/release.sh "$@"
