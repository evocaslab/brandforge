---
id: D-261123-rust-port
status: accepted
date: 2026-11-23
reopen_when: a needed transform (font parsing, raster export) has no maintained Rust crate, or the Rust build cannot match the reference output byte for byte
---

# Port the tool to Rust, Python stays the reference until cut-over

## Context

brandforge turns a brand file (`brand.yaml` plus masters) into tokens, SVG variants, favicons, raster files and a brand
book, and checks the kit for leaks. The first version is Python and needs uv, Python and a pinned resvg binary (or a
Docker image) to run. The full reasoning, the name lookups and the port plan: [docs/design/name-and-language.md](../design/name-and-language.md).

## Drivers

- One static binary to install, no interpreter and no downloaded helper.
- The raster export already depends on resvg, which is a Rust crate.
- Same input, same bytes out: the idempotency test and the golden outputs must keep passing.

## Considered options

| Option | Fits the drivers | Cost | Hard to undo | Evidence |
| --- | --- | --- | --- | --- |
| **Port to Rust step by step (model, `check`, `build`, book, cut-over), Python as the reference until the last step** (chosen) | yes | a port of every finding code and output, compared on the sample kit | no: Python stays until the suite passes | docs/design/name-and-language.md, the idempotency test, the JSON Schema |
| Stay on Python | no: uv, Python and the resvg binary stay | none now | no | the current install steps in README.md |
| Rewrite in one step | partly: no reference to compare against during the rewrite | high risk of silent output drift | yes | none |

## Decision

In the context of a public file-transform tool that already depends on a Rust renderer, facing an install that needs
an interpreter and a downloaded binary, we chose a step-by-step port to Rust with the Python build as the byte-for-byte
reference over staying on Python or a one-step rewrite, to achieve one static binary with the same output, accepting a
period with two implementations.

## Consequences

- Good: one binary replaces uv, Python and the resvg download; the language-neutral suite (schema, golden outputs,
  idempotency) checks both builds.
- Bad: until cut-over every change lands in both implementations or waits; font parsing needs a Rust crate picked after
  a docs check.
