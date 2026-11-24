---
id: B-261124-public-brand-kit
status: todo
requested: 2026-11-24
area: docs
size: m
priority: 12
request: R-2611240152-8d82
---

# Public-ready: brand kit and brand book

Filed from the public-candidates round (request R-2611240152-8d82); the failing line comes from `just repos-public-ready evocaslab/brandkit` (run in evocaslab/hq).

The `brand-kit` check fails (it names a missing `brand.yaml` and/or a brand book: `BRAND.md` or `docs/brand*`). Use HQ's ready kit `docs/design/tool-brands/brandforge/` (`brand.yaml`, `BRAND.md`, logos, fonts, favicon) in evocaslab/hq: copy it in, adapt the book to this repo, and keep one display-name source. Standard: [public-repo-standard](https://github.com/evocaslab/hq/blob/main/practices/public-repo-standard.md) rule 3.

## Done when

- A tracked `brand.yaml` and a brand book page exist; the display name comes from the brand file only.
- `just repos-public-ready evocaslab/brandkit` (run in evocaslab/hq) prints `ok      brand-kit`.
