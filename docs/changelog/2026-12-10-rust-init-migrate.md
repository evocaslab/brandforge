# Rust port: `init`, `init --from` and `migrate`

- The Rust binary now has `init` (the sample kit is built in), `init --from` and `migrate`, with the Python tool's
  messages and exit codes. `tests/data/parity/bootstrap.json` pins what `init --from` guesses.
- `migrate` writes the same model as Python; the YAML layout and the `--dry-run` diff come from other libraries
  (`serde-saphyr`, `similar`), so those bytes differ.
