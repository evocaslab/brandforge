# Animated mark on a catalog card

Status: decided 2026-12-20 (R-2612121247-9ac1), backlog item `B-261212-docs-catalog-icons-and-tool-docs-style` (HQ).
Design only: nothing here is built.

## Question

What moves in a tool's mark, so that it moves only while a pointer or keyboard focus is on the tool's card in the docs
catalog (<https://docs.evocaslab.com/>), never on PyPI, not under reduced motion, and with no script?

## Today

- `animation:` already writes an animated SVG with all motion inside `@media (prefers-reduced-motion: no-preference)`.
- The catalog shows that file in an `<img>`, forces it to play once on load, and its own `search.js` reloads it on
  mouse hover or click.
- Pointer events do not reach an SVG shown through `<img>`, so a `:hover` rule inside the mark never matches there.

## Decision

**A kit adds one more asset, a short loop. The catalog shows the still mark and swaps in the loop with CSS on card hover
or focus.**

| Point | Rule |
| --- | --- |
| What moves | only the mark's one accent element (a spark, a check, a tier bar). The tile, the outline and any letters stay still |
| Presets | `slide`, `fade`, `fade-out` or `colour` with `back: true`, and `loop: true` on the animation (the only presets that may loop) |
| Timing | one cycle of at most 1.2 s, there and back, so the first and last frames are the master |
| Asset | id `animated-mark-hover` (`generated/animated-mark-hover.svg`); the play-once `animated-mark` stays for the README and the brand book |
| Where | catalog cards only. Not PyPI, crates.io or npm, and not the top of the README: nothing there links the hover file |
| Trigger | `.tool-card:hover` and `.tool-card:focus-within` swap the two `<img>` elements in the catalog's stylesheet |
| Reduced motion | twice: the swap rule sits inside `@media (prefers-reduced-motion: no-preference)`, and the SVG keeps its own guard |
| Script | none in the mark, and none for this effect |
| Touch | no hover, so the card shows the still mark; nothing is lost, the mark is decoration (`alt=""`) |

## Why a loop and not the play-once file

A browser does not restart an image's animation when CSS reveals it. Measured on 2026-12-20 with Playwright's Chromium
and Firefox: a 2 s animation in an `<img>` hidden by CSS and shown on hover.

| Animation in the hidden image | Chromium | Firefox |
| --- | --- | --- |
| plays once | never seen moving: it had already ended | moved on the first hover only |
| loops | moved on every hover, from an arbitrary phase | moved on every hover |

The arbitrary phase is why the cycle is short and goes there and back. Safari was not tested.

## Not chosen

- **Keep the reload in `search.js`** and only stop the play on load: restarts from the first frame and can use every
  preset, but it needs script.
- **Hover rules inside the SVG** with the mark inline or in `<object>`: puts a repo's SVG into the catalog's document,
  which the catalog's checks exist to prevent.
- **Animate the whole `<img>` from the catalog's CSS**: no kit change, but every mark would move the same way.

## Work this implies (not started)

1. brandforge: nothing in the code; the presets above already produce the file.
2. Each kit: add the `animated-mark-hover` asset.
3. Catalog: collect `brand/generated/animated-mark-hover.svg`; do not rewrite its `infinite` to one play (today
   `served_mark` does that to every animation); add the two-image markup and the CSS swap. A tool without the file keeps
   today's behaviour until its kit has one.

The loop starts only on the reader's own pointer or focus and stops when it leaves, so it is not motion that "starts
automatically" in the sense of WCAG 2.2.2; that is our reading, not an audit.
