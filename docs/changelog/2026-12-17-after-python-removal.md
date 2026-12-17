# After the Python removal: docs and schema ids (2026-12-17)

- `ARCHITECTURE.md` describes the Rust modules in `crates/brandforge/src/`.
- README: the two JSON Schemas are maintained by hand (there is no generator), with the steps to change a key; paths
  that pointed into the removed `src/brandforge/` are fixed.
- The `$id` of `brand.schema.json` and `brand.schema-2.json` points into `crates/brandforge/assets/`.
- A test now holds the `exports` enum of both schemas equal to the model's export names (before: schema 1 only).
