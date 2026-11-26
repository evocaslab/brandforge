# claude/fragment-manifest: `book --folio` writes a folio fragment pair

Request R-2611242055-17a3, item B-261126-brandforge-fragment-manifest (HQ backlog).

- `brandforge book <dir> --folio <page-folder> [--id brand]` writes `brand.fragment.html`, `brand.fragment.json`
  (`folio_fragment: 1`) and `brand.tokens.css`, so a folio overview includes the brand book with
  `- include: {id: brand}` instead of an iframe.
- The fragment has no style or script, ids prefixed `brand-`, headings from `h3`; fonts and sources are listed by
  SHA-256 (folio inlines each font once and reports a stale fragment after an edit).
- Checked with `folio build` (folio 3a89010) on the repo's own kit: the page builds with one `@font-face` per font
  file, and an edit to `brand.yaml` fails the build as stale.
