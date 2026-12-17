# Quality: format, lint and tests of the Rust workspace. `q-check` is the gate.

# Format check, clippy and tests of the workspace (the golden corpus in tests/golden and the parity vectors in
# tests/data are the recorded output of the former Python reference).
q-rust:
    cargo fmt --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace

# The gate.
q-check: q-rust

# Scan the whole git history for secrets (gitleaks).
q-secrets:
    prek run gitleaks-history --hook-stage manual --all-files
