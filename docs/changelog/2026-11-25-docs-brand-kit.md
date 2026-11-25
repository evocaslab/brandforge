# docs-brand-kit: brandforge's own brand kit and brand book

Request: R-2611251011-e526 (item B-261124-public-brand-kit, from R-2611240152-8d82).

- `brand/` holds the tool's own kit: `brand.yaml`, `brand.config.json` (the one source of the display name),
  `BRAND.md` (the brand book, English and Ukrainian), logos, favicon, Inter fonts (OFL-1.1) and hero/social/banner
  images.
- `brandforge check .` passes with 0 errors; the warnings are the logos' dark-theme colours (by design) and
  `not-built` (generated files are not committed).
