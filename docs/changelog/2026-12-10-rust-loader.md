# Rust loader and `resolve`

The Rust crate reads `brand.yaml` as the Python tool does: schema 1 and 2, `extends:` chains, `development`,
`profile`, and the same rules with the same messages. It checks shapes against the two shipped JSON Schemas, so a shape
error names the same place but is worded by the `jsonschema` crate. `brandforge resolve` is ported. Parity vectors:
`tests/loader_cases.py`.
