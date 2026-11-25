# feat-fonts: self-hosted brand fonts

Requests: R-2611220000-38f5.

- `brand.yaml`: per font role an optional `files:` list (`path` in the kit, `weight`, `style`, `unicode_range`), a
  `license_file`, and `required_chars` (per font, or once at the top level).
- `build`: `@font-face` rules in `generated/tokens.css` (`font-display: swap`, urls relative to `generated/`) and a
  `fonts` group in `tokens.json`. Without files the output is unchanged.
- `preview` (page and fragment): the files are embedded as base64 `data:` URIs, so the book stays one file with no
  network; a size note appears on the page and in the command output.
- `check`: `font-file-missing`, `font-not-woff2`, `font-license-missing` (an OFL font with files needs its licence
  text), `font-glyphs-missing` (cmap coverage through fontTools, limited to the file's `unicode_range`; default set is
  Latin letters, the Ukrainian alphabet and the apostrophe U+2019), `font-unreadable`.
- New dependency: `fonttools[woff]` (reads woff2; pulls in brotli).
