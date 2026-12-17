# feat/motion-presets: sequences, loops, slide and colour for animated marks

Request R-2612101806-9ed3.

- Presets `fade-out`, `slide` (`from_offset`, `to_offset`) and `colour` (`from_colour`, `to_colour`); options `opacity`
  and `back`; `loop` on the animation.
- When one of them is used, the parts of a target compile into one timeline per property
  (`src/brandforge/timeline.py`) and one `animation:` list per target. Animations without them build byte for byte as
  before.
- `check` reports a `colour` target with no paint of its own and two selectors that match one element.
- Both JSON Schemas and the Rust model carry the new fields. Examples: `examples/motion/` (built by a test).
