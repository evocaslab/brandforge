# feat/motion-review: choose the still frame, frame sheets

Request R-2612101806-9ed3.

- `still: end | <seconds>` on an animation: `build` computes that moment (`src/brandforge/still.py`) and writes it as
  static CSS rules. Animations without it build byte for byte as before.
- `brandforge frames DIR [--out D] [--count N]` writes one self-contained HTML frame sheet per animation.
- Both JSON Schemas and the Rust model carry `still`.
