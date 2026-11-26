# chore/evocaslab-holder-brandkit: the package is evocaslab-brandkit, the CLI is brandkit

Request: R-2611262105-f46c (maintainer decision: library packages are named `evocaslab-*`; `brandforge` becomes
`evocaslab-brandkit`, CLI command `brandkit`).

- Python: distribution `evocaslab-brandkit`, import package `evocaslab_brandkit` (`src/evocaslab_brandkit/`), console
  script `brandkit`. Schema `$id`s point at `evocaslab/brandkit/raw/main/src/evocaslab_brandkit/`.
- Rust: crate `crates/brandkit`, package `evocaslab-brandkit`, `[lib] name = "brandkit"`.
- Generated names: `generated/brandkit-animate.js`, `data-brandkit-anim`, `data-brandkit-replay`, the DTCG extension
  key `dev.brandkit`, the manifest `generator` `brandkit`, the book's storage key `brandkit-preview`. A kit built by
  `brandforge` shows these files as stale until `brandkit build` runs once; pages that used the old attribute names
  need the new ones (no alias).
- Docker image `brandkit:local`; the golden corpus was refreshed (rasters unchanged).
- Not changed: the tool's own brand in `brand/` (wordmark and texts still say `brandforge`) and the history in
  `docs/changelog/`; the own-brand update is a follow-up.
