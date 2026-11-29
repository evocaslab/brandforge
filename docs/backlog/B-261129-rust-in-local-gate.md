---
id: B-261129-rust-in-local-gate
status: todo
requested: 2026-11-29
area: quality
size: s
priority: 8
request: R-2611232048-3ae5
---

# Rust checks in the local gate, not only in CI

`just q-check` runs ruff, basedpyright, pytest and the boundaries; `just q-rust` (cargo fmt, clippy, test) runs only in
GitHub CI (`check.yml`, job `rust`). `repos-ship` gates with `q-check`, so a branch that breaks the Rust parity test
lands green locally. 2026-11-29: the `design-md` exporter needed a matching `EXPORT_NAMES` entry in
`crates/brandforge/src/model.rs`; only a manual `q-rust` run caught it.

## Plan

Make `q-check` run `q-rust` too (or a prek hook on `crates/**`, `src/brandforge/brand.schema*.json` and
`src/brandforge/exporters/**` that runs it). Measure the added time; cargo's incremental build should keep it small.

## Done when

A branch that adds a Python exporter without the Rust name fails `just q-check`; the gate time grows by under 30 s on
a warm cache.
