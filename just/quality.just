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

q-check: q-lint q-types q-test
