# schema-2-model: the `schema: 2` file shape (pre-release)

Request: R-2611240915-5553.

- New grouped shape: `identity`, `tokens` (palette primitives plus semantic colour roles with `{palette.x}` aliases),
  `assets`, `outputs`, `checks`, `book`. Pydantic models in `config2.py`, JSON Schema `brand.schema-2.json`
  (generated; `brand.schema.json` is unchanged and stays the schema-1 file).
- The tool reads schema 1 and 2: a schema-2 document is normalised to the schema-1 shape, so `check`, `build` and
  `book` use one internal model and every existing test is unchanged. The schema file is chosen by the `schema:` key,
  and model errors on a schema-2 file name schema-2 paths.
- Marked pre-release in the README until the first public tag.
- Not in the shape yet: `profile`, `extends`, voice, legal, type scale, other outputs (designed, nothing consumes them).
