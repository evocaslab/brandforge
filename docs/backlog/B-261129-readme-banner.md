---
id: B-261129-readme-banner
status: todo
requested: 2026-11-27
area: build
size: m
priority: 20
request: R-2611220008-8723
---

# README banner, `readme-header.md` and social cards (rollout S2)

Slice S2 of HQ's brand-kit rollout (HQ `docs/design/brand-rollout.md`, item `B-261127-brandkit-rollout-s1-s4`).

## Plan

1. `build` writes `generated/banner.svg` and `banner-dark.svg`: the mark and the name (and tagline), the text as paths
   from a pinned font file (no `<text>`, so GitHub renders it the same everywhere), light and dark colours from roles.
2. `generated/readme-header.md`: a `<picture>` with `prefers-color-scheme` sources for both banners, kept current by
   `build --check`.
3. Social cards: `social-1200x630.png` and `social-1280x640.png` (GitHub) from an SVG, with resvg.

## Done when

- Two builds give no diff (idempotency test); golden corpus refreshed.
- The banner reads on GitHub light and dark (contrast of the name colour on both GitHub backgrounds, test).
- README lists the outputs.
