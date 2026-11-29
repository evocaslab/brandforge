---
id: B-261129-extends-family-kits
status: todo
requested: 2026-11-27
area: model
size: m
priority: 19
request: R-2611220008-8723
depends_on: [B-261129-readme-banner, B-261129-profile-must-haves]
---

# `extends:` for family kits (rollout S4)

Slice S4 of HQ's brand-kit rollout (HQ `docs/design/brand-rollout.md`, item `B-261127-brandkit-rollout-s1-s4`). The
merge rules and test vectors come from HQ `docs/backlog/B-261113-branding-config.md`.

## Plan

1. `extends: <path>` in `brand.yaml` names a family file (vendored into the repo, a relative path, no URL); the kit
   inherits roles, pairs, fonts, masters and legal, and overrides by the merge rules.
2. Test vectors from B-261113 as table tests; a cycle or a missing parent is a `check` error.

## Done when

- A library kit with only `name` and `extends` builds a banner (test).
- The merge vectors pass; README documents the key.
