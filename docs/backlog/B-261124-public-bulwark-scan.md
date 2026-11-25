---
id: B-261124-public-bulwark-scan
status: todo
requested: 2026-11-24
area: tooling
size: s
priority: 12
request: R-2611240152-8d82
---

# Public-ready: record a bulwark scan (unknown)

Filed from the public-candidates round (request R-2611240152-8d82); the failing line comes from `just repos-public-ready evocaslab/brandkit` (run in evocaslab/hq).

The `bulwark-scan` check reports `unknown`: no bulwark in a workflow, hook or justfile. Add the scan as a recipe (and, where a workflow runs the gate, a step) so a result is recorded; findings are fixed or recorded one by one. Standard: [public-repo-standard](https://github.com/evocaslab/hq/blob/main/practices/public-repo-standard.md) rule 7.

## Done when

- A recipe or workflow step runs bulwark; the result is clean or every finding is recorded in `docs/`.
- `just repos-public-ready evocaslab/brandkit` (run in evocaslab/hq) prints `ok      bulwark-scan`.
