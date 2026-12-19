# Quality: format, lint and tests of the Rust workspace. `q-check` is the gate.

# Format check, clippy and tests of the workspace (the golden corpus in tests/golden and the parity vectors in
# tests/data are the recorded output of the former Python reference).
q-rust:
    cargo fmt --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace

# Every file has a licence and a copyright holder (REUSE.toml).
q-reuse:
    uvx --from reuse==6.2.0 reuse lint

# Licence texts of the linked crates, for a release archive (about.toml lists the accepted ones); needs cargo-about
q-notices out="target/THIRD-PARTY-LICENSES.txt":
    mkdir -p "$(dirname "{{ out }}")"
    cargo about generate --locked --fail --workspace about.hbs -o "{{ out }}"

# The gate.
q-check: q-rust q-reuse

# Scan the whole git history for secrets (gitleaks).
q-secrets:
    prek run gitleaks-history --hook-stage manual --all-files
