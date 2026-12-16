# Rust loader words schema problems as Python does (B-261216-rust-loader-schema-messages, R-2612152039-704d)

An invalid kit now gives the same loader lines in Rust and Python: values are shown with Python's `repr`
(`'assets' is a required property`, `3 is not of type 'array'`), an `anyOf` shows its deepest branch, and the schema
path leaves out the `$ref` steps (`#/properties/assets/items/properties/path/type`). The parity vectors no longer
exempt `(schema ` lines; new cases cover a missing property, a wrong type, an extra key, an enum, an optional field
and list items, in both schema versions.
