---
id: B-261129-exports-real-tool-check
status: blocked
blocked_by: evocaslab/brandforge#7
requested: 2026-11-29
area: quality
size: s
priority: 7
request: R-2611231422-0368
---

# Run the real Vale and DESIGN.md linter on the exports

The `vale` and `design-md` exporters are checked against their specs' rules in pure Python; the tests that run the
real tools (`vale`, `design.md lint` from npm `@google/design.md` 0.4.1) skip because neither is installed. Two open
risks: Vale's `\b` is ASCII-only in Go, so a Cyrillic banned word may never match; the DESIGN.md linter's real verdict
on our front matter is unverified.

## Plan

Install both pinned in CI (vale release binary with sha256; `npx @google/design.md@0.4.1` with npm's lockfile or a
pinned tarball) and run the two skipped tests there. If the Cyrillic word does not match, emit the rule with
`nonword: true` and explicit boundaries for non-ASCII words and pin it with the real-Vale test.

## Done when

Both real-tool tests run (not skip) in CI and pass; the README's Cyrillic warning is either removed or confirmed.

## Progress

- 2026-11-29: parked. The session sandbox refused downloading and running the two third-party binaries; asked in
  brandforge#7 (default: CI only, pinned and sha256-checked).
