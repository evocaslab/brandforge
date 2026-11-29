---
id: B-261129-rust-model-exports
status: todo
requested: 2026-11-29
area: build
size: s
priority: 5
request: R-2611232048-3ae5
---

# Rust port: `exports` (and `voice`) in the brand model, covered by the parity test

The Python model gained `exports:` (schema 1 top level, schema 2 `outputs.exports`; an enum of the registry names in
both JSON Schemas) and gains `voice:` (B-261129-voice-and-vale). The Rust port's `crates/brandforge/src/model.rs` has
neither field; its structs use `deny_unknown_fields`, so a kit that lists `exports:` or has a `voice:` block fails to
parse in Rust while Python accepts it. This is also why the sample kit does not list `brand-yml` yet.

## Plan

Add `exports: Vec<String>` (unique, names from the Python registry) and the `voice` block to `model.rs` and its
schemars output; extend `crates/brandforge/tests/parity.rs` with mutations for both (an unknown format, a duplicate,
a valid list; a valid and a broken `voice:` block) so the Rust schema gives the same verdict as `brand.schema.json`.

## Done when

`parse_brand` accepts a kit with `exports: [brand-yml]` and a `voice:` block; the parity test covers both fields and
passes; `just q-check` passes.
