---
id: B-261129-design-md-export
status: todo
requested: 2026-11-23
area: build
size: s
priority: 10
request: R-2611231422-0368
depends_on: [B-261129-exporters-interface, B-261129-voice-and-vale]
---

# Exporter `design-md`: `generated/DESIGN.md` for coding agents

Slice 4 of HQ `B-261123-brandkit-voice-and-exports`; feeds HQ `B-261123-design-md-per-ui-repo`.

## Plan

Front matter token block: `colors` with light and dark groups, `typography`, `motion`; then Voice and Do's and Don'ts
sections from `voice:` (left out when the kit has none). Target the DESIGN.md spec version named in the HQ research.

## Done when

A dev-time test runs the DESIGN.md CLI `lint` when it is installed (skipped otherwise); a unit test checks the front
matter parses and holds every role; two builds give no diff; README lists the exporter.
