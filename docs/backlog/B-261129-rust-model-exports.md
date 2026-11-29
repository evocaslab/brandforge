---
id: B-261129-rust-model-exports
status: todo
requested: 2026-11-29
area: build
size: s
priority: 5
request: R-2611232048-3ae5
---

# Rust port: `exports` in the brand model, covered by the parity test

The Python model gained `exports:` (schema 1 top level, schema 2 `outputs.exports`; an enum of the registry names in
both JSON Schemas). The Rust port's `crates/brandforge/src/model.rs` does not have it (`voice` landed in both with
B-261129-voice-and-vale); its structs use `deny_unknown_fields`, so a kit that lists `exports:` fails to parse in Rust
while Python accepts it. This is also why the sample kit lists no opt-in format (`brand-yml`, `vale`) yet.

## Plan

Add `exports: Vec<String>` (unique, names from the Python registry) to `model.rs` and its schemars output; extend
`crates/brandforge/tests/parity.rs` with mutations (an unknown format, a duplicate, a valid list) so the Rust schema
gives the same verdict as `brand.schema.json`. Then consider listing an opt-in format in the sample kit and refresh
the golden corpus.

## Done when

`parse_brand` accepts a kit with `exports: [brand-yml, vale]`; the parity test covers the field and passes;
`just q-check` passes.
