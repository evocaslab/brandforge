# evocaslab-brandforge

<img src="brand/logo-full-en.svg" alt="brandforge: the brandforge logo" height="64">

<!-- dossier:readme-badges:start -->

[![CI](https://github.com/evocaslab/brandforge/actions/workflows/check.yml/badge.svg)](https://github.com/evocaslab/brandforge/actions/workflows/check.yml) [![Release](https://img.shields.io/github/v/tag/evocaslab/brandforge?sort=semver&label=release)](https://github.com/evocaslab/brandforge/tags) [![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](https://github.com/evocaslab/brandforge/blob/HEAD/LICENSE) ![MSRV 1.85](https://img.shields.io/badge/MSRV-1.85-blue)

<!-- dossier:readme-badges:end -->

brandforge is a CLI that builds and checks an app's brand files (colour tokens, logo variants, favicon, icons, contrast
report, brand book) from one `brand.yaml` and a few master SVGs.

Status: v0.4, in development: the command set may still change between minor versions.

## Install 📦

Release binaries are on the [releases page](https://github.com/evocaslab/brandforge/releases); while it lists no `v*`
release, install from a clone (below).

From a release binary (one file, no Python, no resvg: PNG and ICO rendering is built in). Pick the archive for your
platform (`x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `x86_64-apple-darwin`, `aarch64-apple-darwin`), check
it against `SHA256SUMS` from the same release, and put `brandforge` on your `PATH`:

```bash
TAG=v0.4.0; TARGET=x86_64-unknown-linux-gnu   # the release tag and your platform
BASE=https://github.com/evocaslab/brandforge/releases/download/$TAG
curl -fsSLO "$BASE/brandforge-$TAG-$TARGET.tar.gz" -O "$BASE/SHA256SUMS"
sha256sum --ignore-missing -c SHA256SUMS      # on macOS: shasum -a 256 --ignore-missing -c SHA256SUMS
tar -xzf "brandforge-$TAG-$TARGET.tar.gz" && install -d ~/.local/bin && install "brandforge-$TAG-$TARGET/brandforge" ~/.local/bin/ && ln -sf brandforge ~/.local/bin/evocaslab-brandforge
brandforge --help
```

From a clone (needs a Rust toolchain, 1.85 or newer):

```bash
cargo install --locked --path crates/brandforge   # installs `brandforge` into ~/.cargo/bin
```

PNG and ICO rendering is built in (resvg is compiled into the binary). For a pinned, reproducible toolchain use the
[Docker image](docs/usage.md#docker).

## Use 🚀

```console
$ brandforge init .
$ brandforge check .
WARNING not-built [generated]: nothing is built yet; run `brandforge build`
0 error(s), 1 warning(s)
$ brandforge build .
$ brandforge resolve animated 64 dark --reduced-motion
generated/still-dark.svg
```

## Docs 📚

- [Usage](docs/usage.md): every command, adopting brandforge in an app, Docker, what `check` and `build` do.
- [Configuration](docs/configuration.md): every optional key of `brand.yaml`.
- [README logo set](docs/readme-logo.md): what each place that shows a README renders.
- [Why brandforge](WHY.md): the idea in plain words, other tools and when to pick one instead.
- [Contributing](CONTRIBUTING.md): the gate, the tests and how to change a key of `brand.yaml`.
- [Architecture](ARCHITECTURE.md) and [user stories](docs/user-stories.md): how it is structured and what it is for.
- [Decision records](docs/decisions/) and [design notes](docs/design/): why it is built this way.
- [Identity statements](docs/methodology/identity-statements.md): how to write a tagline, mission, vision and values.
- [Needs](docs/needs.md): what to install to work on it.
- [Security](docs/security.md): the last scan record; report a vulnerability privately ([SECURITY.md](SECURITY.md)).
- [Changelog](CHANGELOG.md): what changed in each version.
- [All docs pages](docs/README.md): the index of `docs/`.
- Reference: the [schema 1 file](crates/brandforge/assets/brand.schema.json) and this repo's own
  [brand](brand/BRAND.md) ([brand.yaml](brand/brand.yaml)).

## Use with AI agents 🤖

`npx skills add evocaslab/brandforge` adds the [agent skill](skills/brandforge/SKILL.md); `brandforge agent-help`
prints every command for an agent. [More](docs/usage.md#use-with-ai-agents).

## How this is built

Most code and documentation is written by AI coding agents under the maintainer's direction, and not every line is
reviewed by a person. [What is checked](CONTRIBUTING.md#how-this-is-built).

## License 📄

Code and examples: licensed under either of the Apache License 2.0 ([LICENSE-APACHE](LICENSE-APACHE)) or the MIT
license ([LICENSE-MIT](LICENSE-MIT)), at your option. Documentation: CC BY 4.0. `brand.schema.json`: CC0. The name
and logo are not licensed; see [TRADEMARKS.md](TRADEMARKS.md). Fonts keep their own (OFL) licences.
Contributions: [CONTRIBUTING.md](CONTRIBUTING.md). Per file: [REUSE.toml](REUSE.toml) and [NOTICE](NOTICE).
