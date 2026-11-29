---
id: B-261129-profile-must-haves
status: todo
requested: 2026-11-27
area: model
size: s
priority: 21
request: R-2611220008-8723
---

# `profile: web|cli|library|docs` with must-haves per profile (rollout S1)

Slice S1 of HQ's brand-kit rollout (HQ `docs/design/brand-rollout.md`, item `B-261127-brandkit-rollout-s1-s4`).
`report.py` hard-codes the web must-haves (favicon, maskable icon, ...), so a CLI or library kit always fails.

## Plan

1. An optional `profile:` key in `brand.yaml` (schema 1 top level; schema 2 under `identity` or top level, whatever
   fits the schema-2 grouping), default `web`, values `web`, `cli`, `library`, `docs`.
2. Must-have files per profile in one table; `report` and `check` read it. A `cli`/`library` kit needs no maskable icon,
   apple-touch icon or web manifest.
3. `report` prints a profile column (text and `--json`). Both JSON Schemas regenerated (`uv run python -m
   brandforge.schema_gen`).

## Done when

- `report` shows a profile column; a CLI kit without a maskable asset passes `check --strict` (test).
- Default stays `web`: existing kits and the golden corpus are unchanged.
- README documents the key.
