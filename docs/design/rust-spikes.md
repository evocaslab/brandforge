# Rust spikes: results

Backlog item `B-261124-brandforge-rust-spikes` (HQ). Design note with the open unknowns:
`docs/design/brandforge-model-schema-rust.md` in HQ. Spikes 1 and 3 are settled; spike 2 (WOFF2) was run on
2026-12-21 and is the new evidence here.

| # | Spike | Chosen | Rejected | Evidence |
| --- | --- | --- | --- | --- |
| 1 | YAML reader | `serde-saphyr` | (settled earlier) | Settled before this note; not re-run. |
| 2 | WOFF2 decode, so `read-fonts` can read the cmap | `woff2-patched` 0.4.0 (Apache-2.0) | `woofwoof` 1.0.2 (works, but see below); `oxifont-webfont` 0.2.2 not tried | Both tried crates decode all 4 `brand/fonts/*.woff2` and give a cmap equal to fontTools' (numbers below). |
| 3 | `migrate` | diff shown, comments not kept | (settled earlier) | Settled before this note; not re-run. |

## Spike 2: WOFF2

Candidates were compared on facts from `cargo info` and crates.io, then two were run.

| Crate | Licence | Last release | Code | Build needs |
| --- | --- | --- | --- | --- |
| `woff2-patched` 0.4.0 | Apache-2.0 | 2025-02-25 | pure Rust; fork of `woff2` with fixes; `brotli` 7 | none (Rust only) |
| `woofwoof` 1.0.2 | MIT OR Apache-2.0 | 2026-01-02 | FFI to vendored Google C++ `woff2` (`vendor/woff2/src/**/*.cc`), Rust `brotli` | a C++ compiler (`cc` build script) |
| `oxifont-webfont` 0.2.2 | Apache-2.0 | 2026-08-06 | pure Rust, `woff2` feature, `oxiarc-brotli` | not tried: about 2.4k downloads, new |

Every licence fits the repo's `MIT OR Apache-2.0` (code) and the REUSE rules (`REUSE.toml`; docs are `CC-BY-4.0`).

Test: a throwaway crate outside the repo (`read-fonts` 0.47 for the cmap) decoded every `brand/fonts/*.woff2`; its cmap
(Unicode subtables, format 4 and 12, as `codepoint glyph-id` lines) was compared byte for byte with fontTools'
(`uv run --with fonttools --with brotli python -I`, all Unicode cmap subtables merged).

| Font | Decoded size, `woff2-patched` | Decoded size, `woofwoof` | cmap entries, fontTools | cmap equal (both crates) |
| --- | --- | --- | --- | --- |
| Inter-cyrillic-400 | 16784 | 16676 | 107 | yes |
| Inter-cyrillic-700 | 16884 | 16780 | 107 | yes |
| Inter-latin-400 | 67136 | 66912 | 230 | yes |
| Inter-latin-700 | 67360 | 67128 | 230 | yes |

Results: 8 of 8 decodes succeeded, 8 of 8 cmaps equal to fontTools, and the two crates' cmaps equal each other. The one
difference: `read-fonts` iterates the format-4 end sentinel `U+FFFF -> glyph 0`; fontTools drops it. The reader must skip
it (filter `0xFFFF`), which is a property of the reader, not of the crates. The decoded byte sizes differ between the
crates (table order and padding), so the decoded bytes are not canonical: compare cmaps, never raw bytes.

Why `woff2-patched`: pure Rust (no C++ toolchain in the release builds for Linux and macOS, no FFI), and no `unsafe`
of our own. Costs to know: its tree has older helper crates (`bitvec`, `thiserror` 1.x, `paste`); run `cargo deny` and
`cargo audit` when it is added, and pin it exactly. Why not `woofwoof`: it needs a C++ compiler and links a C++
library, which the release workflow does not have today; it is the fallback if `woff2-patched` ever fails on a font.

Not verified: `oxifont-webfont` (not run); fonts other than the four Inter subsets (for example a variable font or a
font with a `glyf` transform edge case); decode speed (not measured, files are 17 to 67 KB); `cargo deny`/`audit`
on the dependency tree. The hand-written fallback (about 100 lines of WOFF2 table reading) is not needed: both
candidates work, so no plan was written for it.
