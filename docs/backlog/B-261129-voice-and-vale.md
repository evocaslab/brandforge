---
id: B-261129-voice-and-vale
status: todo
requested: 2026-11-23
area: model
size: m
priority: 12
request: R-2611231422-0368
depends_on: [B-261129-exporters-interface]
---

# `voice:` block, shown in the book, exported as a Vale style

Slice 2 of HQ `B-261123-brandkit-voice-and-exports`.

## Plan

1. `voice:` in brand.yaml (both schemas, optional): personality adjectives each with its opposite ("plain, not
   bland"), do/don't pairs, banned words per language (with a suggested replacement), and product-name spellings.
   Tone stays prose; no rule is derived from it.
2. The brand book shows a Voice section when the block is present.
3. Exporter `vale`: `generated/vale/Brand/Banned.yml` (`extends: substitution` or `existence`, level `error`) and a
   vocabulary file for the spellings (`generated/vale/config/vocabularies/Brand/accept.txt`). Targets Vale 3.
4. Sample kit gets a short synthetic `voice:` block.

## Done when

A test runs the generated style through Vale when `vale` is installed (skipped otherwise) on a text with a banned word
and gets an error; two builds give no diff; README documents the block.
