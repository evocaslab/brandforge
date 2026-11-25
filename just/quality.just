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

q-check: q-lint q-types q-test
