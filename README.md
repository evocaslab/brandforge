# evocaslab-brandforge

brandforge is a CLI that builds and checks the brand files of an app from one `brand.yaml` and a few master SVGs.

<img src="brand/logo-full-en.svg" alt="brandforge: the brandforge logo" height="64">

<!-- dossier:readme-badges:start -->

[![CI](https://github.com/evocaslab/brandforge/actions/workflows/check.yml/badge.svg)](https://github.com/evocaslab/brandforge/actions/workflows/check.yml) [![Release](https://img.shields.io/github/v/tag/evocaslab/brandforge?sort=semver&label=release)](https://github.com/evocaslab/brandforge/tags) [![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](https://github.com/evocaslab/brandforge/blob/HEAD/LICENSE) ![MSRV 1.85](https://img.shields.io/badge/MSRV-1.85-blue)

<!-- dossier:readme-badges:end -->

- **What.** Colour tokens for light and dark, SVG variants, a favicon, PNG/ICO icons, a contrast report and a one-file
  brand book page, from the command `brandforge`.
- **Why.** One source file instead of hand-made copies; a second `build` changes nothing, and `check` catches drift.
- **How.** Install a release binary or build from a clone ([Install](#install)), then `brandforge build .`.

Status: v0.4, in development: the command set may still change between minor versions. The command is one static Rust binary
built from `crates/brandforge`; the Python reference package it was ported from has been removed (its recorded output
lives on as the golden corpus in `tests/golden/` and the parity vectors in `tests/data/`). Why it is built this way: the [decision records](docs/decisions/).

## In plain words

brandforge takes your logo drawings and colours and makes every icon, logo variant and colour file from them, then
checks the result.

Think of a print shop that keeps one original of your design. You ask for a badge, a poster or a shop sign, and each
is made from that original, so they all match. Before anything leaves the shop, someone checks that the lettering can
be read against its background. When you change the original, everything is made again from it. It is worth it when
your design appears in many places, and not when you need one picture once.

A small example, run in your project folder:

```bash
brandforge init .    # creates brand/brand.yaml (your colours and names) and sample SVG drawings
brandforge build .   # writes icons, light and dark logos and colour files to brand/generated/
brandforge check .   # reports unreadable colour pairs, missing files and out-of-date output
```

Where the picture of a print shop breaks:

- It does not design for you: the sample drawings are placeholders that you replace with your own.
- Passing `check` means the listed rules hold, such as contrast for the colour pairs you declared, not that the design
  is good.
- It does not deliver anything: your app or site still has to use the files in `brand/generated/`.

## Install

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
tar -xzf "brandforge-$TAG-$TARGET.tar.gz" && install "brandforge-$TAG-$TARGET/brandforge" ~/.local/bin/ && ln -sf brandforge ~/.local/bin/evocaslab-brandforge
brandforge --help
```

From a clone (needs a Rust toolchain, 1.85 or newer):

```bash
cargo install --locked --path crates/brandforge   # installs `brandforge` into ~/.cargo/bin
```

PNG and ICO rendering is built in (resvg is compiled into the binary). For a pinned, reproducible toolchain use the
[Docker image](docs/usage.md#docker).

## Commands

| Command | What it does |
| --- | --- |
| `brandforge init <dir> [--from <app>] [--from-image <png> [--name <name>]]` | Creates `<dir>/brand/` with a sample `brand.yaml` and master SVGs; `--from` guesses name, colours and masters from an existing app (favicon, logo, manifest, `index.html`) and prints what it guessed; `--from-image` takes the dominant colours of a raster logo as roles (AA pairs adjusted until they pass) and writes draft masters (traced with `vtracer` or `potrace` when on `PATH`, else a placeholder). |
| `brandforge init <dir> --light --name <name> --tagline <text> --colour <#RRGGBB> [--letters <AB>] [--shape <s>] [--profile <p>]` | Creates a [light kit](docs/configuration.md#light-kit-mark-in-brandyaml-optional) for a tool or library without a designer: one small `brand.yaml`, no drawings. `build` makes the mark, the wordmark, the favicon and the README header from it. |
| `brandforge init <dir> --light --family <file> …` | A light kit of a [family](docs/configuration.md#family-kits-extends-in-brandyaml-optional): only its name, tagline, letters and shape. |
| `brandforge init <dir> --light --preview …` | One offline page with colour and shape options; writes no kit. |
| `brandforge family-update <dir> --from <file> [--dry-run]` | Brings the copied family file up to date and prints the diff. |
| `brandforge upgrade <dir> [--dry-run]` | Turns a light kit into a [full one](docs/configuration.md#from-light-to-full); the mark looks the same. |
| `brandforge check <dir> [--json] [--strict]` | Validates the kit. Exit 0 ok, 1 findings, 2 no kit or bad usage. |
| `brandforge build <dir> [--check \| --install]` | Writes `brand/generated/`; `--install` also writes the [installed copies](docs/configuration.md#installed-copies-install-in-brandyaml-optional). A second run changes nothing; `--check` lists stale files and copies. |
| `brandforge book <dir> [--out F] [--fragment F] [--folio D]` | Writes the brand book: `brand/generated/brand-book.html` (kept by `build` and ignored by `check`), or `--out F` elsewhere, or an embeddable fragment with `--fragment F`, or a [folio fragment pair](docs/usage.md#a-folio-fragment-an-overviews-brand-tab) into the page folder `D`. |
| `brandforge migrate <dir> [--dry-run] [--json]` | Rewrites `brand.yaml` from schema 1 to the grouped [schema 2](docs/configuration.md#schema-2-pre-release) (pre-release). `--dry-run` prints the diff and writes nothing; the result is proven to read back as the same brand before it is written; YAML comments are not carried over (the old file is in git). A schema-2 file is left alone. Exit 0 ok, 1 not migratable, 2 no kit. |
| `brandforge dev add-item\|add-variant\|comment\|set-status\|sketch <dir> ...` | Edits the `development:` block of `brand.yaml` ([Explorations](docs/configuration.md#explorations-development-in-brandyaml-optional)). |
| `brandforge report <registry> [--repos-root D] [--json]` | Read-only. Lists the repos of a registry (a directory with `work.yaml` / `personal.yaml`, or one YAML file) with each kit's [profile](docs/configuration.md#kit-profile-profile-in-brandyaml), status, missing must-have forms and files for that profile, stale files, marks that look the same, and a summary line. |
| `brandforge frames <dir> [--out D] [--count N]` | Writes one [frame sheet](docs/configuration.md#reviewing-motion-brandforge-frames) per animation, to review motion. |
| `brandforge readme-logo <dir> [--check]` | Writes the [README logo set](docs/readme-logo.md) into `brand/readme-logo/` and checks it; `--repo`/`--tag` print tag-pinned URLs for package registries. |
| `brandforge resolve <form> <size> <theme> [--reduced-motion] [--dir D] [--json]` | Prints the file to show. |
| `brandforge formats [--json]` | Read-only, needs no kit. Lists every [export format](docs/configuration.md#export-formats-exports-in-brandyaml-optional): name, spec and version, always on or opt-in, output files, a note. |
| `brandforge agent-help` | Prints a plain-text page for AI agents: commands, flags, exit codes, the `--json` shapes ([Use with AI agents](#use-with-ai-agents)). |

`generated/manifest.json` records the brandforge version that built it. A `build` over the output of another version
says so and lists the generated files the previous build did not make (`new <path>`), so they can be adopted or
committed.

## Documentation

- [Usage](docs/usage.md): [Docker](docs/usage.md#docker), what [`check`](docs/usage.md#what-check-covers) covers,
  what [`build`](docs/usage.md#what-build-writes) writes, [icons](docs/usage.md#browser-extension-icons-generatedextension),
  [banner](docs/usage.md#readme-banner-and-social-cards), [brand book](docs/usage.md#the-brand-book) and the
  [resolver](docs/usage.md#resolver).
- [Configuration](docs/configuration.md): every optional key of `brand.yaml`, such as the
  [light kit](docs/configuration.md#light-kit-mark-in-brandyaml-optional),
  [family kits](docs/configuration.md#family-kits-extends-in-brandyaml-optional),
  [export formats](docs/configuration.md#export-formats-exports-in-brandyaml-optional),
  [animation](docs/configuration.md#animation-animation-on-an-asset) and
  [fonts](docs/configuration.md#self-hosted-fonts-fonts-in-brandyaml).
- [Contributing](CONTRIBUTING.md): the gate, the tests and how to change a key of `brand.yaml`.
- [Why brandforge](WHY.md): other tools and when to pick one instead.
- [Architecture](ARCHITECTURE.md), [user stories](docs/user-stories.md), [design notes](docs/design/) and the
  [changelog](CHANGELOG.md). The [schema 1 file](crates/brandforge/assets/brand.schema.json), and this repo's own
  [brand](brand/BRAND.md) ([brand.yaml](brand/brand.yaml)).

## Adopting brandforge in an app

1. `brandforge init . --from .` bootstraps `brand/` from the app's favicon, logo, manifest and theme colour and prints
   what it guessed; review `brand/brand.yaml` (texts, fonts, pairs).
2. `brandforge check .` until it is clean (`--strict` in CI).
3. `brandforge build .` and commit `brand/generated/`.
4. Wire it in: link `brand/generated/tokens.css` (or import it from your CSS), point the favicon and manifest icons at
   `brand/generated/favicon.svg`, `favicon.ico` and `png/`, and set `<meta name="theme-color">` from the primary role.
5. Gate line for the app's `justfile` or CI: `brandforge check . --strict && brandforge build . --check`.
6. `brandforge report <registry>` shows which repos of a registry still have no kit.

## Example

```console
$ brandforge init .
$ brandforge check .
WARNING not-built [generated]: nothing is built yet; run `brandforge build`
0 error(s), 1 warning(s)
$ brandforge build .
$ brandforge resolve animated 64 dark --reduced-motion
generated/still-dark.svg
```

## Use with AI agents

brandforge ships what a coding agent needs: one skill, [skills/brandforge/SKILL.md](skills/brandforge/SKILL.md) (Agent
Skills format, no scripts), and `brandforge agent-help`, a plain-text page with every command, flag, exit code and
`--json` shape. Needs brandforge 0.2.0 or newer.

The long form `evocaslab-brandforge` is the same command and cannot clash with another tool; scripts, hooks and agent
skills call it. For the short form where only the long one is on PATH: `alias brandforge=evocaslab-brandforge`.

```bash
npx skills add evocaslab/brandforge
```

Or point the agent at `skills/brandforge/SKILL.md` in a clone. The `--json` contract: `check`, `resolve`, `report`,
`migrate` and `formats` take `--json`; every output carries `schema_version` (now 1), bumped only when a key is removed, renamed or
retyped. Exit codes: 0 ok, 1 findings or failure, 2 usage error. The agent should not install or upgrade brandforge
itself: the user does (see Install).

## How this is built

Most of this code and documentation is written by AI coding agents (Claude Code and others) under the maintainer's
direction. Before a change lands, CI checks formatting, lints (clippy) and runs the tests; commit hooks scan for
secrets (gitleaks) and audit the workflows (zizmor), and a nightly run repeats the gate and scans the whole history.
Not every line is reviewed by a person, so read the code with that in mind, and report a problem as described under
[Security](#security).

## Security

Report a vulnerability privately, never in a public issue: see [SECURITY.md](SECURITY.md). The last scan record is in
[docs/security.md](docs/security.md).

## License

Code and examples: licensed under either of the Apache License 2.0 ([LICENSE-APACHE](LICENSE-APACHE)) or the MIT
license ([LICENSE-MIT](LICENSE-MIT)), at your option. Documentation: CC BY 4.0. `brand.schema.json`: CC0. The name
and logo are not licensed; see [TRADEMARKS.md](TRADEMARKS.md). Fonts keep their own (OFL) licences.
Contributions: [CONTRIBUTING.md](CONTRIBUTING.md). Per file: [REUSE.toml](REUSE.toml) and [NOTICE](NOTICE).

## Needs

Generated from `needs.yaml` (`needs render`).

<!-- needs:begin (generated by scripts/needs.py render; do not edit) -->
| Need | Contexts | Level | Why |
| --- | --- | --- | --- |
| `git` (tool) | develop, ci | required | version control |
| `uv` (tool) | develop, ci | required | runs the needs app and the other uv scripts |
| `prek` (tool) | develop, ci | required | runs the quality gate hooks |
| `gh` (tool) | develop, release | optional | pull requests, issues and releases |
| `brandforge` (tool) | release | optional | the Rust binary that builds and checks a brand kit (release archive, checked against SHA256SUMS) |
| `cargo` (tool) | develop, ci | required | builds, tests and lints the Rust binary (just q-rust) |
| `node` (tool) | develop, ci | optional | markdownlint for the docs |
<!-- needs:end -->
