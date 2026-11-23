# feat/brand-yaml-json-schema: a JSON Schema for brand.yaml

Requests: R-2611231339-a003, R-2611231342-9e7f. Backlog: B-261123-brand-yaml-json-schema.

- `src/brandkit/brand.schema.json` (JSON Schema Draft 2020-12, `$schema` pinned) describes the shape of brand.yaml:
  keys, types, hex pattern, enums, no unknown keys. It is generated from the pydantic model
  (`uv run python -m brandkit.schema_gen`); a test fails when the committed file and the model differ.
- Every brand.yaml is validated against it first (in `parse_brand`, so `check`, `build` and `preview` all do it).
  A problem line reads `roles.muted.light: '#4B5F5' does not match '^#[0-9A-Fa-f]{6}$' (schema brand.schema.json #/...)`:
  the YAML path, the cause and the schema path. The model's cross-field rules (contrast, glyph coverage, per-language
  text keys equal to `languages`, shared light values) stay in code and run only when the shape is valid.
- Editors: add `# yaml-language-server: $schema=<path or URL of brand.schema.json>` as the first line of brand.yaml.
- New runtime dependency: `jsonschema`.
