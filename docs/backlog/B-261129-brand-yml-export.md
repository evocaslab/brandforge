---
id: B-261129-brand-yml-export
status: todo
requested: 2026-11-23
area: build
size: s
priority: 11
request: R-2611231422-0368
depends_on: [B-261129-exporters-interface]
---

# Exporter `brand-yml`: `generated/_brand.yml` for Quarto and Shiny

Slice 3 of HQ `B-261123-brandkit-voice-and-exports`. brand.yml (Posit) is the file Quarto and Shiny read.

## Plan

`meta` (name, link), `logo` (`small`/`medium`/`large` from the assets, light and dark), `color` (`palette` plus the
roles mapped to `foreground`, `background`, `primary`, ...), `typography` (self-hosted fonts as file sources, base and
headings families). Paths relative to `generated/`.

## Done when

The output validates against brand.yml's published JSON Schema, vendored into `tests/fixtures/` with its source URL and
version (the test loads nothing from the network); two builds give no diff; README lists the exporter.
