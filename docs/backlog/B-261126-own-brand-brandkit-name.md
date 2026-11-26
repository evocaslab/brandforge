---
id: B-261126-own-brand-brandkit-name
status: todo
requested: 2026-11-26
area: docs
size: s
priority: 0
request: R-2611262105-f46c
---

# The tool's own brand in `brand/` still says brandforge

The package and CLI became `evocaslab-brandkit` / `brandkit` (R-2611262105-f46c), but `brand/brand.yaml`,
`brand/BRAND.md`, the wordmark SVGs ("brandforge: кузня бренду") and the generated `brand/brand-book.html` still carry
the old name. A new wordmark and tagline are a brand decision (HQ `/brand` flow), not a text replace.

**Done when.** `grep -rn brandforge brand/` finds nothing, `brandkit check brand/.. --strict` passes, and the tagline
was chosen by the maintainer (or the default named in a maintainer question).
