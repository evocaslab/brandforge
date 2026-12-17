# Rust port: SVG helpers

- The Rust library has `svgtools`: the safety scans, colour remapping, one-colour and dark variants, composing on a
  background, path and safe-zone geometry and the background tile, with the same output as the Python tool, to the bit
  for measured reaches. `tests/data/parity/svg.json` pins it (`tests/svg_cases.py`). No command uses it yet (that
  comes with `check` and `build`).
- XML is read with `roxmltree`, not expat: the text of a parse error differs, DTD attribute defaults are not applied,
  and `<?xml version="2.0"?>` and `xmlns:a=""` are accepted.
