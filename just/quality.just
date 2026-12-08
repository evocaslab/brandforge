# Quality: format, lint, types, tests. `q-check` is the gate.

q-fmt:
    uv run ruff format .

q-lint:
    uv run ruff format --check .
    uv run ruff check .

q-types:
    uv run basedpyright

q-test:
    uv run pytest --cov --cov-report=term-missing:skip-covered

# Rust port: format check, clippy and tests of the workspace (Python stays the reference).
q-rust:
    cargo fmt --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace

# Rewrite tests/golden/ from a fresh build of the sample kit (needs resvg; records its version).
[group('quality')]
q-golden-refresh:
    uv run python -m tests.refresh_golden

# Layer rules of ARCHITECTURE.md (text matching, no build); also run by `dossier check`.
q-boundaries:
    bash scripts/boundaries.sh

# Python half of the gate (CI's `gate` job; its `rust` job runs `q-rust`).
q-py: q-lint q-types q-test q-boundaries

# The gate: the Python reference and the Rust port (a Python change can break the Rust parity test; warm cargo ~1 s).
q-check: q-py q-rust

# Scan the whole git history for secrets (gitleaks).
q-secrets:
    prek run gitleaks-history --hook-stage manual --all-files
