# Rust port: fonts, banner and lockup text

- The Rust library has `fonts` (file lookup, `unicode-range`, glyph coverage), `glyphs` (a font file read for drawing),
  `banner` (README banner, `readme-header.md`, social cards, contrast rows) and `lockup` (a lockup master's text drawn
  as paths). The path text is byte-identical to the Python tool's (fontTools `SVGPathPen`); `tests/banner_cases.py`
  computes the vectors, `tests/data/parity/banner*.json` (five files, each under the 500 KB hook limit) pins them. No command uses it yet.
- Fonts are read with `read-fonts` (tables) and `woff2-patched` (WOFF2 decode, pure Rust). Not supported, and read as
  "no font" where Python would draw: CFF outlines, cubic glyf points, point-anchored components, components nested
  deeper than 8, GPOS PairPos formats 3 and 4.
- `html.unescape` in a lockup's text knows every numeric reference and 36 named ones (the legacy and common set), not
  all of HTML5. Digits in `font-weight` and numbers are ASCII only.
