---
id: B-261124-public-license
status: todo
requested: 2026-11-24
area: docs
size: s
priority: 12
request: R-2611240152-8d82
---

# Public-ready: add a LICENSE and declare it in the manifests

Filed from the public-candidates round (request R-2611240152-8d82); the failing line comes from `just repos-public-ready evocaslab/brandkit` (run in evocaslab/hq).

The `license-readme` check fails: no `LICENSE` file (and the README needs a license section). The license choice is the maintainer's: ask with a `maintainer-question` (default per [licensing](https://github.com/evocaslab/hq/blob/main/practices/licensing.md)) before adding text; then add `LICENSE`, the README section and the manifest `license` fields.

## Done when

- The maintainer answered the license question; `LICENSE` and a README license section exist.
- `just repos-public-ready evocaslab/brandkit` (run in evocaslab/hq) prints `ok      license-readme`.
