---
id: B-261124-public-workflows
status: todo
requested: 2026-11-24
area: tooling
size: m
priority: 12
request: R-2611240152-8d82
---

# Public-ready: check and release workflows

Filed from the public-candidates round (request R-2611240152-8d82); the failing line comes from `just repos-public-ready evocaslab/brandkit` (run in evocaslab/hq).

The `workflows` check fails (it names a missing check workflow on push/pull_request and/or a release workflow on a version tag). Add `.github/workflows/check.yml` running the same gate as the local one and a release workflow (build, checksums, provenance or trusted publishing, no publish step until the maintainer decides); actions pinned by SHA, read-only default token, no self-hosted runner ([public-repo-standard](https://github.com/evocaslab/hq/blob/main/practices/public-repo-standard.md) rule 5).

## Done when

- Both workflows exist and the check workflow passes on a pushed branch.
- `just repos-public-ready evocaslab/brandkit` (run in evocaslab/hq) prints `ok      workflows`.
