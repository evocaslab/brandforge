# feat/book-animations: every animated asset in the brand book, large, with Replay

Requests: R-2611220333-7ecc, R-2611220456-1729, R-2611220500-d971.

- `brandkit preview` (and `--fragment`): the Animation section lists every animated asset in a large cell with a note,
  loop or once, size and a Replay button that is keyboard operable and named in both languages. Each animation replays
  when scrolled into view. Reduced motion shows the end frame and a note; Replay plays a short version.
- The cells are data-URI `<img>`s (no class or keyframe collisions, no inline SVG scoping); one inline script
  (`templates/anim.js`) is in the page and in the fragment, with no network and no namespace URL.
- Asset `note:` (localized) is shown in the cell.
- New preset `draw-fill` (outline draws, fill fades in, outline fades out).
- `check`: a reduce block that animates only opacity is no longer `reduced-motion-unguarded`.
- Removed the single `#anim` / `#replay` block.
- A "Loop" toggle button (`aria-pressed`, named per asset, uk and en) sits next to Replay in every play-once cell: it
  replays the animation every cycle (longest delay + duration, plus a pause) while the cell is on screen, for review;
  press again to stop. Under reduced motion it plays the short version. Endless animations (a loader) get no Loop
  button (R-2611220819-867c).
