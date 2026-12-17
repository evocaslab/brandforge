# Rust `dev` commands (R-2612152039-704d)

The Rust binary gained `brandforge dev add-item | add-variant | comment | set-status`. They rewrite only the
`development:` block of brand.yaml (written as `yaml.safe_dump(width=110)` does, via `pyyaml::safe_dump_width`), keep the
rest of the file byte for byte, validate the whole file before writing, and print the same lines and exit codes as the
Python tool. Vectors: `tests/dev_cases.py` (`dev.json`), test `crates/brandforge/tests/parity_dev.rs`.

Gaps: a JSON Schema failure (bad `--kind`, `--date` or status) is worded by the `jsonschema` crate, as in the other
ported commands; the block is read as YAML 1.2 (`yes` stays a string); a block without `items:` stops with a message
where Python prints a traceback. `devtab.py` is the book's Explorations tab renderer and stays with the `book` port.
