---
id: B-261129-sample-font-body-weight
status: todo
requested: 2026-11-29
area: build
size: s
priority: 5
request: R-2611220008-8723
---

# The sample kit's only Inter face is SemiBold: body text renders at 600

Follow-up of the README banner (b47b56c). The sample kit (`brandforge init`) now declares one Inter file, a SemiBold
(600) subset, so the banner can draw the name. `tokens.css` emits it as the only `@font-face` of the `sans` family, so a
browser most likely draws normal-weight text (400) with the 600 face: the brand book and any app using the sample tokens
look bolder than intended. Not checked in a browser yet.

## Plan

1. Confirm in a browser (the brand book of a fresh `init`).
2. Pick one: add a Regular (400) subset from the same release next to the SemiBold one (about 16 KB more); or mark a
   font file `banner_only: true` (used by the banner, not emitted in `tokens.css`); or a `check` warning when a family
   has no file within 100 of weight 400.

## Done when

Normal text in the sample brand book renders at weight 400, with a test on the emitted `@font-face` rules.
