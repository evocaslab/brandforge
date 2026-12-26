# Five small wrong results

- Two presets without a timeline on one target make one `animation:` rule, so both play.
- `build` stops when a declared asset and a derived `-dark` or `-mono` variant would both be written under one name.
- The brand book escapes `&` in a link address once.
- `migrate` keeps an empty `voice:` or `cvd:` block.
- `currentColor` counts as known only where the element or one of its ancestors sets `color`, or a style sheet does.

What to do: rename an asset that `build` now refuses. A drawing that relied on a `color` elsewhere is now reported as
not judged for contrast.
