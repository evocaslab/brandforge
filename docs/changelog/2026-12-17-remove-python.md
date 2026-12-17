# Python reference removed (R-2612101808-3ab2)

The Python package (`src/brandforge`), its pytest suite, `pyproject.toml`, `uv.lock` and the `q-py` half of the gate are
gone; the Rust binary is the only implementation. `tests/golden/` and `tests/data/` stay as the recorded output the Rust
tests compare against. The `gate` CI job, the wheel/sdist and PyPI release jobs and the Python-only exporter tool
fixtures are removed; `versions.yaml` reads the version from `crates/brandforge/Cargo.toml`.
