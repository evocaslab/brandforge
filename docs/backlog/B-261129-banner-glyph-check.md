---
id: B-261129-banner-glyph-check
status: todo
requested: 2026-11-29
area: model
size: s
priority: 4
request: R-2611220008-8723
---

# Warn when the banner font lacks a glyph of the name or tagline

Follow-up of the README banner (b47b56c). `banner.py` draws a character the font lacks as `.notdef` (an empty box)
without a warning; `font-glyphs-missing` only covers the declared required character set, which need not contain every
letter of the name or tagline.

## Plan

In `check`, when the banner has a font, test each character of the default-language name and tagline against the
font's cmap; a missing one is a warning `banner-glyph-missing` naming the characters.

## Done when

A kit whose tagline uses a character outside the sample subset gets the warning (test); the sample kit gets none.
