---
id: B-261124-public-registry-plan
status: todo
requested: 2026-11-24
area: docs
size: xs
priority: 12
request: R-2611240152-8d82
---

# Public-ready: registry entry needs a one-line description and manifest licenses

Filed from the public-candidates round (request R-2611240152-8d82); the failing line comes from `just repos-public-ready evocaslab/brandkit` (run in evocaslab/hq).

The `registry-plan` check fails: the HQ registry entry (`registry/shared/*.yaml` in evocaslab/hq) has no `description`, and where a manifest exists (`package.json`, `pyproject.toml`, `Cargo.toml`) it declares no license. The registry edit is an HQ change (`area: review` there, or a one-line commit from HQ); the manifest license follows the license chosen for this repo ([licensing](https://github.com/evocaslab/hq/blob/main/practices/licensing.md)). Check the current failure text first, it names what is missing.

## Done when

- The registry entry has `description:` and each manifest declares the license.
- `just repos-public-ready evocaslab/brandkit` (run in evocaslab/hq) prints `ok      registry-plan`.
