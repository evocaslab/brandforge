# Rust cut-over in the repo (R-2612152039-704d)

The Rust binary is now the shipped command:

- The crate embeds its own templates and schemas (`crates/brandforge/assets/`); no code reads `src/brandforge/`, and a
  test pins it. While the Python package exists a second test checks that the two copies are equal.
- `release.yml` builds the binary for linux and macOS (x86_64, aarch64) on a version tag, writes `SHA256SUMS` and a
  build provenance attestation, and attaches them to the tag's GitHub Release. Nothing runs without a pushed tag.
- The `Dockerfile` builds the binary from the locked dependencies (resvg is compiled in); the README installs from a
  release archive with a checksum, or with `cargo install --locked --path crates/brandforge`; `needs.yaml` lists the
  binary and `cargo`.
- Acceptance test: the binary builds the golden sample kit twice with no diff, byte-equal to `tests/golden/sample-kit`
  (PNG and ICO included), and `check --strict`, `book` and `report` agree with it.

The Python package stays as the reference until it is removed.
