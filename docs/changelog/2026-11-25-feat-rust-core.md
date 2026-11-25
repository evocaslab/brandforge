# feat-rust-core: Rust workspace, typed `brand.yaml` model and generated schema (port step 1, part 1)

Request: R-2611232144-5785 (`B-261123-brandkit-rust-port`). Python stays the reference.

- `Cargo.toml` workspace and `crates/brandforge` (package `evocaslab-brandforge`, not published yet).
- `brandforge::model`: the schema 1 `brand.yaml` as strict serde types (unknown keys refused), cross-field rules in
  `Brand::problems`, `parse_brand`, and `json_schema()` generated with `schemars`.
- `tests/parity.rs`: the sample kit loads in Rust, and the Rust-generated schema gives the same verdict as the
  Python `brand.schema.json` on the sample kit and ten single-fault mutations.
- Not done yet in step 1: `migrate` 1 to 2 (needs the `schema: 2` shape from
  `B-261124-brandforge-golden-corpus-schema-2`), the wider fixture parity and the YAML spike over every fixture.
- Run: `just q-rust`.
