# Releases: a version tag starts .github/workflows/release.yml (scripts/release/).

# Cut a release: clean pushed main, CHANGELOG section, green gate, annotated tag v<version>; `push` pushes it
[group('release')]
[positional-arguments]
release version *push:
    scripts/release/release.sh "$@"
