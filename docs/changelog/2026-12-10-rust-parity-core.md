# Rust port: colour rules, asset resolver, first commands

Internal: the Python package stays the tool until the Rust binary has parity (R-2612101808-3ab2).

- `crates/brandforge` has a `brandforge` binary with `--version` and `formats [--json]`.
- Library ports of `contrast.py`, `cvd.py` and `assets.py` (records, favicon source, fallback resolver).
- `tests/data/parity/` holds what Python computes; pytest fails when it is stale and the Rust tests compare with it
  (refresh: `uv run python -m tests.parity_vectors`).
- Not ported: `init`, `check`, `build`, `book`, `resolve` (needs the loader: `extends`, `profile`, `development`,
  schema 2), `report`, `dev`, `migrate`, `agent-help`.
