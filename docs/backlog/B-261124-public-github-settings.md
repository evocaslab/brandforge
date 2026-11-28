---
id: B-261124-public-github-settings
status: blocked
ready: false
blocked_by: brandforge#3
requested: 2026-11-24
area: docs
size: s
priority: 12
request: R-2611240152-8d82
---

# Public-ready: GitHub security settings not visible (unknown)

Filed from the public-candidates round (request R-2611240152-8d82); the failing line comes from `just repos-public-ready evocaslab/brandforge` (run in evocaslab/hq).

The `github-settings` check reports `unknown`: no admin token, or a private repo on a free plan. Read-only evidence of secret scanning, push protection, Dependabot and branch protection is needed. This is a step the maintainer can run (admin token) or confirm after the repo is created on a plan that exposes the settings; file it as a `manual-action` issue (`just docs-actions-add`). Reasoning: [supply-chain-security](https://github.com/evocaslab/hq/blob/main/practices/supply-chain-security.md#before-a-repo-goes-public).

## Done when

- A `manual-action` issue exists for the maintainer with the exact commands.
- `just repos-public-ready evocaslab/brandforge` (run in evocaslab/hq) prints `ok      github-settings`.

## Update 2026-11-25

Manual-action issue filed: evocaslab/brandforge#3 (exact commands). Left: the maintainer enables the settings, then the
check is re-run.
