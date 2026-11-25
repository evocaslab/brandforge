# golden-corpus-schema-2: golden corpus of the sample kit

Request: R-2611240915-5553.

- `tests/golden/sample-kit/` freezes `init`, `build`, `book` and `book --fragment` of the sample kit: text files
  byte-exact, PNG files committed, ICO files too.
- `tests/golden/sample-kit.meta.json` holds the resvg version (0.45.1, the Docker image's), an RGBA pixel hash per PNG
  and the directory entries plus a hash per image of each ICO.
- `tests/test_golden.py` builds twice and diffs against the corpus; the PNG/ICO part is skipped with a reason when resvg
  is absent or another version.
- `just q-golden-refresh` rewrites the corpus (needs resvg).
- `tests/data/resolve-vectors.json` and `tests/data/golden-dev-panel.html` stay where they are and remain part of the
  oracle for a port.
