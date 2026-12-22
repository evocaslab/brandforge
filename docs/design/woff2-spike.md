# WOFF2 decode spike (B-261124-brandforge-rust-spikes, spike 2)

Question: which Rust crate decodes `.woff2` so that `read-fonts` sees the same cmap as Python fontTools?
Run 2026-12-21; the scratch crate lived outside the repo (`~/.cache/claude-tmp/woff2-spike`).

## Decision

Use **`woff2-patched` 0.4.0** (pure Rust, Apache-2.0) with `read-fonts` 0.47. Reject **`woofwoof` 1.0.2**
(passes the same checks, but wraps vendored C++ and needs a C++ compiler in every release build).

## Evidence

| | `woff2-patched` 0.4.0 (chosen) | `woofwoof` 1.0.2 (rejected) | `oxifont-webfont` 0.2.2 (not run) |
| --- | --- | --- | --- |
| Licence | Apache-2.0 | MIT OR Apache-2.0 (vendors Google woff2, MIT) | Apache-2.0 |
| Last release | 2025-02-25 (2 releases) | 2026-01-02 (3 releases) | 2026-08-06 (7 releases, first 2026-06) |
| Downloads (total / recent) | 196k / 130k | 116k / 16k | 2.4k / 1.4k |
| Maintenance | fork of woff2-rs, last push 2025-02-25, 2 open issues, not archived | active author, repo state not read (GitHub API rate-limited) | young, fast-moving, small user base |
| Code | pure Rust, 0 `unsafe` lines in `src/`; 24 crates in the tree (`brotli` 7, `bitvec`, `bytes`, `thiserror`, `four-cc`, `safer-bytes`) | Rust FFI + C++ through `cc` build script; 9 crates in the tree (`brotli` 7, `cc`) | pure Rust, `woff2` feature pulls `oxiarc-brotli`; also needs `oxifont-parser`; MSRV 1.89 |
| API | `convert_woff2_to_ttf(&mut impl Buf) -> Result<Vec<u8>, DecodeError>` | `decompress(&[u8]) -> Option<Vec<u8>>` (no error detail) | not read |
| 8 files decoded | 8 of 8 | 8 of 8 | not run |
| cmap equal to fontTools | 8 of 8 | 8 of 8 | not run |
| Truncated input (half of file) | clean `Err`, no panic | clean `None`, no panic | not run |

Files: `brand/fonts/Inter-{cyrillic,latin}-{400,700}.woff2` (4), `tests/fixtures/org-kit/fonts/*.woff2` (2),
`tests/golden/sample-kit/fonts/*.woff2` (2). cmap sizes: 107, 107, 230, 230, 313, 313, 313, 313 code points.
The decoded TTF bytes differ between the two crates (for example 67136 against 66912 bytes for
`Inter-latin-400`), but both give the same cmap; do not compare decoded bytes, compare tables.

How the check ran: for each file, decode, read cmap with `read-fonts` (format 4 and 12 subtables of Unicode and
Windows 1/10 records, code point to glyph id), compare to fontTools (`getGlyphID` of the same records, run with
`uv run --with fonttools --with brotli`). Result: equal on every file except one extra entry, `U+FFFF -> gid 0`,
the format 4 end sentinel that `read-fonts` iterates and fontTools hides. Filter `cp == 0xFFFF` in the port.

## Why `woff2-patched`

- Pure Rust: the release workflow builds linux and macOS binaries; no C++ toolchain or `cc` step to cross-build.
- Better error type than `Option`, and the largest recent download count of the three.
- Apache-2.0 is fine for the repo (REUSE check needs the licence of the crate only in `cargo deny`, not in files).

Risks to accept: one maintainer, last release 2025-02; mitigated by a pinned version, the 8-file parity test
(add it as a Rust test in the port, with fontTools cmaps stored as golden files), and the fallback below.

## Fallback (not needed now)

If the crate dies or breaks: the WOFF2 container is a 48-byte header, a table directory (flag byte, optional tag,
UIntBase128 sizes) and one Brotli stream. A reader that handles only untransformed tables plus `glyf`/`loca`
reconstruction is the hard part (about 300 lines for the glyf transform: triplet-encoded points, flags, composite
glyphs). A cmap-only reader is far smaller (about 100 lines: header, directory, Brotli with the `brotli` crate, pick the
`cmap` table, which is never transformed), and enough if brandforge only needs cmaps (coverage check), not a full TTF.
Decide which when the port's real need is known.

## Not checked

- `oxifont-webfont` was not run (two candidates were asked for); its metadata is from `cargo info` and crates.io only.
- `woofwoof` GitHub activity (API rate limit); `woff2-patched` has no CI that I looked at.
- Only Inter subsets were tested: no CFF-flavoured font, no font collection, no composite-glyph-heavy font.
- Decode speed and a cross-compile of `woofwoof` on macOS were not measured.
- Licences of transitive crates (`cargo deny`) were not run.
