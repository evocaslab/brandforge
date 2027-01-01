# Contributing

Open an issue or a pull request. The rules for changes are in [AGENTS.md](AGENTS.md); `just q-check` must pass.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as
defined in the Apache-2.0 license, is dual licensed `MIT OR Apache-2.0` (documentation: CC BY 4.0), without any
additional terms or conditions.

Every commit of an outside contribution carries a `Signed-off-by` line (`git commit --signoff`): with it you certify
the [Developer Certificate of Origin 1.1](https://developercertificate.org/). There is no contributor agreement.

## Development

`just q-check` is the gate: `just q-rust` (cargo fmt, clippy and the tests of the workspace). CI runs the same checks
on every pull request (the `gate` and `rust` jobs), and a daily `nightly` workflow repeats the whole gate on `main`.
Once per clone, `prek install` adds the commit hooks. See [AGENTS.md](AGENTS.md) and
[ARCHITECTURE.md](ARCHITECTURE.md).

The command is one static Rust binary built from `crates/brandforge`; the Python reference package it was ported from
has been removed (its recorded output lives on as the golden corpus in `tests/golden/` and the parity vectors in
`tests/data/`).

`tests/golden/` freezes the outputs of the sample kit: text files byte-exact, PNG as a committed file plus a hash of
its decoded RGBA pixels, ICO as directory entries plus a hash per embedded image (`sample-kit.meta.json`). The corpus
is the recorded output of the former Python reference; change it only with a reviewed diff.

## How this is built

Most of this code and documentation is written by AI coding agents (Claude Code and others) under the maintainer's
direction. Before a change lands, CI checks formatting, lints (clippy) and runs the tests; commit hooks scan for
secrets (gitleaks) and audit the workflows (zizmor), and a nightly run repeats the gate and scans the whole history.
Not every line is reviewed by a person, so read the code with that in mind, and report a problem as described under
[the security policy](SECURITY.md).

## The JSON Schemas

`brand.schema.json` (`schema: 1`) and `brand.schema-2.json` (`schema: 2`), both in `crates/brandforge/assets/`, are
**maintained by hand**. They were first generated from the model of the former Python package; no generator replaces it.
To add or change a key of `brand.yaml`, edit together:

1. the type in `crates/brandforge/src/model.rs` (and `grouped.rs` if `schema: 2` places the key elsewhere);
2. both schema files;
3. a mutation for the key in `crates/brandforge/tests/parity.rs`.

`parity.rs` checks that `brand.schema.json` and the schema derived from the Rust types give the same verdict on the
sample kit and on its listed mutations, and that both files list the export names of the model. It is not a full
equivalence proof, and `brand.schema-2.json` is covered only by the kits of the loader and `migrate` tests.

A key of the `mark:` block (the [light kit](docs/configuration.md#light-kit-mark-in-brandyaml-optional)) goes into
`light::Spec` in `crates/brandforge/src/light.rs`, `brand.schema-light.json` and `crates/brandforge/tests/light_kit.rs`
instead: the block is taken out before the other schemas see the file.

## Adding an export format

Adding a format: a module in `crates/brandforge/src/exporters/` with a pure render function, an entry in
`formats::REGISTRY`, and its name in `model::EXPORT_NAMES` and in the `exports` enum of both
[JSON Schemas](#the-json-schemas). Every path it writes is relative, under `generated/` and listed in the entry's
`outputs`.
