# Vendored: the brand.yml schema (Posit)

Third-party files, copied byte for byte so a validator of the `brand-yml` export loads nothing from the network. The
validator was part of the removed Python test suite; no Rust test reads these files yet.

- Project: brand.yml, <https://posit-dev.github.io/brand-yml/>, repository <https://github.com/posit-dev/brand-yml>.
- Commit: `ffd9b0aec3ce75385abfb911907d2679479b9350` (main, 2026-09-23). The schema files last changed in
  `6210deb49fbbfc9581fc1cbef739137a216675b0` (2024-11-26, "update schema to match quarto v1.6.37").
- `brand.schema.json`: `schema/brand.schema.json`, the published JSON Schema (2020-12, `$defs` filtered from Quarto's
  `json-schemas.json`). sha256 `acd5aee0856ac9142c750f11295a9f8a652597dc6e521ad49e3e174f7a8b88be`.
- `brand.schema.yml`: `schema/brand.schema.yml`, the same definitions in Quarto's schema language. It keeps what the
  JSON export drops (`closed: true`, `required`); the validator reads those two keys from it.
  sha256 `788993cb54cacdfec4fc5cd1bc27b889cc8ca940c1f1ed22e1e80aa3c948f311`.
- Licence: MIT, Copyright (c) 2024 Posit Software, PBC; the notice is in `LICENSE-brand-yml.md` (the repository's
  `LICENSE.md`).

Refresh: download both files from a newer commit, update the commit and hashes here and the `brand-yml`
`spec_version` in `crates/brandforge/src/formats.rs`, then run `just q-check`.
