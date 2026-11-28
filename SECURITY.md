# Security policy

## Supported versions

Only the latest release on `main` gets fixes. Older tags are not patched; upgrade to the latest one.

## Reporting a vulnerability

Please do not open a public issue. Use GitHub's private vulnerability reporting instead:
**Security** tab of this repository, then **Report a vulnerability**.

Include what you found, how to reproduce it, and the version (tag or commit). You get a first answer within 7 days.
A confirmed issue is fixed in a new release, and the advisory names you unless you ask otherwise.

## Scope

brandforge reads a `brand.yaml` and SVG files from disk and writes generated files; it makes no network calls
(`scripts/boundaries.sh` enforces this). Untrusted SVG input is in scope: anything that makes a build run scripts,
fetch external resources, or write outside the output folder is a vulnerability.
