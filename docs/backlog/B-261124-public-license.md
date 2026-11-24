---
id: B-261124-public-license
status: todo
requested: 2026-11-24
area: docs
size: s
priority: 12
request: R-2611240152-8d82
---

# Public-ready: add the decided LICENSE and declare it in the manifest

Filed from the public-candidates round (request R-2611240152-8d82); the failing line comes from `just repos-public-ready evocaslab/brandkit` (run in evocaslab/hq).

The `license-readme` check fails: no `LICENSE` file and no README license section. The licence is already decided, so there is no maintainer question (correction R-2611240201-df24: "We had decided about license earlier. Even had research."). Sources: the HQ research note `docs/research/2026-11-23-public-repo-licences.md` and [licensing](https://github.com/evocaslab/hq/blob/main/practices/licensing.md). Decision table: Rust `MIT OR Apache-2.0`; Python and npm packages MIT; schemas CC0; text and docs CC BY 4.0; fonts keep OFL; name, logo and brand all rights reserved.

Language mix of this repo: Python package (`pyproject.toml`, `src/*.py`, hatchling), a JSON schema (`src/brand.schema.json`), docs, no Rust or npm. So: code MIT, `brand.schema.json` CC0, docs CC BY 4.0, any brand name or logo reserved, fonts keep OFL.

## Steps

1. `LICENSE`: the MIT text for the code (copyright holder as in the other evocaslab repos).
2. `NOTICE`: states the split (code MIT; `src/brand.schema.json` CC0; `docs/` and prose CC BY 4.0; name, logo and brand all rights reserved; fonts under their own OFL licences).
3. `pyproject.toml`: `license = "MIT"` (SPDX) under `[project]`.
4. `README.md`: a "License" footer with the same split and a link to `LICENSE` and `NOTICE`.

## Done when

- `LICENSE`, `NOTICE`, the manifest `license` field and a README license section exist.
- `just repos-public-ready evocaslab/brandkit` (run in evocaslab/hq) prints `ok      license-readme`.
