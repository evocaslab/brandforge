# evocaslab-brandforge

brandforge is a CLI that builds and checks the brand files of an app from one `brand.yaml` and a few master SVGs.

<img src="brand/logo-full-en.svg" alt="brandforge: the brandforge logo" height="64">

- **What.** Colour tokens for light and dark, SVG variants, a favicon, PNG/ICO icons, a contrast report and a one-file
  brand book page, from the command `brandforge`.
- **Why.** One source file instead of hand-made copies; a second `build` changes nothing, and `check` catches drift.
- **How.** Install a release binary or build from a clone ([Install](#install)), then `brandforge build .`.

Status: v0.2, in development: the command set may still change between minor versions. The command is one static Rust binary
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

From a release binary (one file, no Python, no resvg: PNG and ICO rendering is built in). Pick the archive for your
platform (`x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `x86_64-apple-darwin`, `aarch64-apple-darwin`), check
it against `SHA256SUMS` from the same release, and put `brandforge` on your `PATH`:

```bash
TAG=v0.3.0; TARGET=x86_64-unknown-linux-gnu   # the release tag and your platform
BASE=https://github.com/evocaslab/brandforge/releases/download/$TAG
curl -fsSLO "$BASE/brandforge-$TAG-$TARGET.tar.gz" -O "$BASE/SHA256SUMS"
sha256sum --ignore-missing -c SHA256SUMS      # on macOS: shasum -a 256 --ignore-missing -c SHA256SUMS
tar -xzf "brandforge-$TAG-$TARGET.tar.gz" && install "brandforge-$TAG-$TARGET/brandforge" ~/.local/bin/
brandforge --help
```

From a clone (needs a Rust toolchain, 1.85 or newer):

```bash
cargo install --locked --path crates/brandforge   # installs `brandforge` into ~/.cargo/bin
```

PNG and ICO rendering is built in (resvg is compiled into the binary). For a pinned, reproducible toolchain use the
Docker image below.

### Docker

The image holds the Rust binary built from the locked dependencies, runs as a non-root user, and takes the base images
by digest. It runs `brandforge <command>` on a mounted directory.

```bash
just docker-build                      # DOCKER_BUILDKIT=1 docker build -t brandforge:local .
just docker-run build .                # docker run --rm -v "$PWD:/work" -w /work brandforge:local build .
docker run --rm --user "$(id -u):$(id -g)" -v "$PWD:/work" -w /work brandforge:local check . --strict
```

Pass `--user` so the generated files belong to you. Bump the base-image digests in the `Dockerfile` on purpose
(`docker buildx imagetools inspect <tag>`); the resvg version is the one pinned in `crates/brandforge/Cargo.toml`.

## Commands

| Command | What it does |
| --- | --- |
| `brandforge init <dir> [--from <app>] [--from-image <png> [--name <name>]]` | Creates `<dir>/brand/` with a sample `brand.yaml` and master SVGs; `--from` guesses name, colours and masters from an existing app (favicon, logo, manifest, `index.html`) and prints what it guessed; `--from-image` takes the dominant colours of a raster logo as roles (AA pairs adjusted until they pass) and writes draft masters (traced with `vtracer` or `potrace` when on `PATH`, else a placeholder). |
| `brandforge check <dir> [--json] [--strict]` | Validates the kit. Exit 0 ok, 1 findings, 2 no kit or bad usage. |
| `brandforge build <dir> [--check]` | Writes `brand/generated/`. A second run changes nothing; `--check` lists stale files. |
| `brandforge book <dir> [--out F] [--fragment F] [--folio D]` | Writes the brand book: `brand/generated/brand-book.html` (kept by `build` and ignored by `check`), or `--out F` elsewhere, or an embeddable fragment with `--fragment F`, or a [folio fragment pair](#a-folio-fragment-an-overviews-brand-tab) into the page folder `D`. |
| `brandforge migrate <dir> [--dry-run] [--json]` | Rewrites `brand.yaml` from schema 1 to the grouped [schema 2](#schema-2-pre-release) (pre-release). `--dry-run` prints the diff and writes nothing; the result is proven to read back as the same brand before it is written; YAML comments are not carried over (the old file is in git). A schema-2 file is left alone. Exit 0 ok, 1 not migratable, 2 no kit. |
| `brandforge dev add-item\|add-variant\|comment\|set-status\|sketch <dir> ...` | Edits the `development:` block of `brand.yaml` ([Explorations](#explorations-development-in-brandyaml-optional)). |
| `brandforge report <registry> [--repos-root D] [--json]` | Read-only. Lists the repos of a registry (a directory with `work.yaml` / `personal.yaml`, or one YAML file) with each kit's [profile](#kit-profile-profile-in-brandyaml-optional), status, missing must-have forms and files for that profile, stale files, and a summary line. |
| `brandforge frames <dir> [--out D] [--count N]` | Writes one [frame sheet](#reviewing-motion-brandforge-frames) per animation, to review motion. |
| `brandforge readme-logo <dir> [--check]` | Writes the [README logo set](docs/readme-logo.md) into `brand/readme-logo/` and checks it; `--repo`/`--tag` print tag-pinned URLs for package registries. |
| `brandforge resolve <form> <size> <theme> [--reduced-motion] [--dir D] [--json]` | Prints the file to show. |
| `brandforge formats [--json]` | Read-only, needs no kit. Lists every [export format](#export-formats-exports-in-brandyaml-optional): name, spec and version, always on or opt-in, output files, a note. |
| `brandforge agent-help` | Prints a plain-text page for AI agents: commands, flags, exit codes, the `--json` shapes ([Use with AI agents](#use-with-ai-agents)). |

`generated/manifest.json` records the brandforge version that built it. A `build` over the output of another version
says so and lists the generated files the previous build did not make (`new <path>`), so they can be adopted or
committed.

`check` covers: strict schema, WCAG 2.2 AA/AAA contrast of the declared pairs in light and dark, every asset exists,
SVG size budget, no external URLs, scripts or `foreignObject`, colours that are not roles, maskable and circle-safe
geometry (a warning when a transform or text makes it unverifiable), a `prefers-reduced-motion` block in animated SVGs,
a colour-vision check, and stale generated files.

A master may adapt itself with its own `@media (prefers-color-scheme: dark)` block. Colours in that block must be some
role's `dark` value (`svg-colour-not-a-role` names the others); the rest of the master uses `light` values. The dark
variant `build` writes keeps the block as written and remaps only the rest.

### `schema: 2` (pre-release)

> **Pre-release.** The `schema: 2` file shape may still change until the first public tag. `schema: 1` stays the
> documented, stable shape; the tool reads both and works on one internal model.

`schema: 2` groups the file by what each block is for: `languages` and `default_language`, then `identity` (name,
tagline, mission, vision, optional [`values`](#values-values-in-brandyaml-optional), [`voice`](#voice-voice-in-brandyaml-optional)), `tokens` (`palette` primitives, semantic `colour` roles, `type.families` and `required_chars`,
`custom` non-colour tokens, `colour_map`), `assets`, `outputs` (`app_icons.background_role`, `exports`), `checks` (`pairs`, `cvd`,
`budgets`), `book` and `development`. A role's `light` and `dark` are a `#RRGGBB` literal or an alias
`{palette.teal-700}`; an alias to an unknown palette entry fails. Its JSON Schema is `crates/brandforge/assets/brand.schema-2.json`
(`brand.schema.json` beside it stays the schema-1 file); both are embedded in the binary. Model
errors name the schema-2 path (`tokens.colour.primary.light`, `checks.pairs`). `profile` and `extends` sit at the top
level in both schemas. Not in the file yet (designed, not built): the type scale, `outputs` beyond `app_icons` and
`exports`.

### The JSON Schemas

`brand.schema.json` (`schema: 1`) and `brand.schema-2.json` (`schema: 2`), both in `crates/brandforge/assets/`, are
**maintained by hand**. They were first generated from the model of the former Python package; no generator replaces it.
To add or change a key of `brand.yaml`, edit together:

1. the type in `crates/brandforge/src/model.rs` (and `grouped.rs` if `schema: 2` places the key elsewhere);
2. both schema files;
3. a mutation for the key in `crates/brandforge/tests/parity.rs`.

`parity.rs` checks that `brand.schema.json` and the schema derived from the Rust types give the same verdict on the
sample kit and on its listed mutations, and that both files list the export names of the model. It is not a full
equivalence proof, and `brand.schema-2.json` is covered only by the kits of the loader and `migrate` tests.

### Values (`values:` in brand.yaml, optional)

How to write and review the tagline, mission, vision and values:
[Tagline, mission, vision and values](docs/methodology/identity-statements.md).

`check` warns (so `--strict` fails), per language, on a tagline over 8 words or equal to the optional `description`
field, on a mission or vision of more than one sentence, and on a mission over 35 words.

Three to five values, each with a word, one line, and one behaviour that shows it, in every language of the kit. The
brand book shows them after the mission and the vision; fewer than three or more than five is refused. Schema 1 takes
the key at the top level, schema 2 under `identity`.

A kit with `extends:` (a product kit) lists one to five values of its own: the family's values are implied, never
copied, and the book links to the family file. A list of six is refused everywhere.

A value may add `costs`: one line per language saying what is given up for it. The book and the `design-md` export
show it. It is optional.

```yaml
values:
  - word: {en: Clarity}
    line: {en: Simple, documented, reproducible.}
    behaviour: {en: So we show real output on every docs page.}
    costs: {en: We ship fewer features per release.}  # optional
  # ... two to four more
```

### Family kits (`extends:` in brand.yaml, optional)

A kit can inherit a family brand file and override parts of it. A library of the Example Co family needs only:

```yaml
schema: 1
name: {en: Example Lib, uk: Приклад Бібл}
profile: library
extends: ../family/brand.yaml   # relative to this file, inside the repository
```

The kit inherits everything of the family file (roles, pairs, fonts, assets and masters, legal, book, ...) and
overrides it by these rules (one pure function, `crates/brandforge/src/inherit.rs`):

- maps merge by key, recursively (`roles: {primary: {light: "#123456"}}` keeps the family's `dark`);
- scalars and lists replace; a list is never appended to (`assets:` in the kit replaces the family's whole list);
- an explicit `null` unsets a key (`legal: null` drops the family's licence block);
- the merged result is checked like any kit: an unknown key, a bad value or a broken reference (a pair naming an
  unknown role) is an error of the kit, wherever it was written.

The value is a relative path to a file in the same repository (vendor the family file in; there is no URL fetch). A
family may extend another (a chain). A URL, an absolute path, a path whose `..` leaves the repository (the nearest
parent with `.git`; without one, the kit's parent directory), a missing family file, a cycle, or a family with another
`schema:` version is a configuration error: `check` reports it and `build` refuses. A kit and its family must use the
same `schema` version (`migrate` refuses a kit with `extends:`; convert the kit and its family files together).

**Inherited files.** A path written in a family file (asset `path` and `dark_path`, font `files[].path` and
`license_file`, `legal.license_file` and `legal.assets.*.license_file`, `book.downloads[].path`, `book.sections[].files`,
`development` variant `path`) is relative to that family file's directory. Before the merge, these values are rebased
onto the kit (`masters/mark.svg` in `../family/brand.yaml` becomes `../family/masters/mark.svg`), so `build`, `check`,
the book and the banner open them as usual. The family directories of the chain count as part of the kit: a path may
point into them (font paths and `check`'s "inside the kit" rules accept them), but nowhere else, and a kit without
`extends:` keeps the strict rules. Paths under `generated/` are not rebased: they name the output of the kit being built.
Generated files always go to the kit's own `generated/`; the family's directory is never written.

### Kit profile (`profile:` in brand.yaml, optional)

`profile: web | cli | library | docs | org` says what the kit is for (top level in schema 1 and schema 2; default `web`, so a
kit without the key behaves as before). It picks the must-haves that `report` lists as missing (one table,
`must_haves` in `crates/brandforge/src/report.rs`):

| Profile | Must-have master forms | Must-have files in `generated/` |
| --- | --- | --- |
| `web` | `mark`, `maskable` | `favicon.svg`, `favicon.ico`, `png/apple-touch-icon.png`, `png/icon-192.png`, `png/icon-512.png`, `png/icon-maskable-512.png`, `tokens.css` |
| `cli` | `mark` | `favicon.svg`, `tokens.css` |
| `library` | `mark` | `favicon.svg`, `tokens.css` |
| `docs` | `mark` | `favicon.svg`, `favicon.ico`, `tokens.css` |
| `org` | `mark`, `circle-safe` | `favicon.svg`, `png/avatar-1024.png`, `banner.svg`, `banner-dark.svg`, `github/profile-header.md`, `png/social-1280x640.png`, `tokens.css` |

A GitHub organisation kit (`profile: org`) gets the 1024 px opaque avatar (from the `circle-safe` master), the light and
dark profile banner, `generated/github/profile-header.md` (a `<picture>` with alt text for the profile README, kept
current by `build --check`) and the 1280 x 640 repository social preview.

A `cli` or `library` kit needs no maskable icon, apple-touch icon or web-manifest icons; `check` never requires a form,
so such a kit passes `check --strict`. `build` still writes every output the masters allow.

### Colour-vision check (`cvd:` in brand.yaml, optional)

`check` simulates protanopia, deuteranopia and tritanopia (Machado, Oliveira & Fernandes 2009, severity 1.0, in linear
RGB) and warns (`cvd-indistinct`, a failure under `--strict`) for every pair of roles in a group whose CIEDE2000
distance is under the minimum, per simulation and for the light and dark sets. Without a `cvd:` block the group is
`success`, `warning`, `danger`, `info` (those that exist) and `primary`, with a minimum of 10.

```yaml
cvd:
  groups: [[success, warning, danger], [primary, accent]]  # roles that must stay distinguishable
  min_delta_e: 10                                           # CIEDE2000, default 10
```

`book` shows each pair as swatches with hex values and the distance, normal and simulated, labelled with text.
A pair under the minimum should differ by an icon or a label too, not by colour alone.

`build` writes: `tokens.css` (`:root`, `prefers-color-scheme`, `[data-theme]`), `tokens.json` (DTCG; plus any
[`exports:`](#export-formats-exports-in-brandyaml-optional) formats), `*-dark.svg`,
`*-mono.svg` (`currentColor`), `favicon.svg` (adapts to the colour scheme), `terminal.json` (below), `manifest.json`, the PNG sizes
(favicon 16/32/48, apple-touch 180, icon 192/512, maskable 512, avatar 400/1024) and `favicon.ico`.

### Export formats (`exports:` in brand.yaml, optional)

Other tools read a brand in their own formats. Each format is one exporter (`crates/brandforge/src/exporters/`) with a name, the spec version it targets and its output files under `generated/`; `brandforge formats`
lists them. `dtcg` (`tokens.json`, W3C DTCG 2025.10) is always on. The others are opt-in: name them under `exports:`
(schema 1: top level; schema 2: `outputs.exports`, beside `app_icons`, since both are build targets):

```yaml
exports: [dtcg]   # schema 2: outputs: {exports: [dtcg]}
```

The default is none, so a kit without the key (or with `exports: []`) builds the same bytes as before; naming an
always-on format is allowed and changes nothing. An unknown name or a name listed twice is a config error that lists
the known names; the JSON Schemas hold them as an enum, so an editor completes them. A format never writes outside
`generated/` and never writes a file another output writes; `build` refuses both.

| Format | Output | Spec | Default |
| --- | --- | --- | --- |
| `dtcg` | `generated/tokens.json` | W3C DTCG 2025.10 | always on |
| `brand-yml` | `generated/_brand.yml` | [brand.yml](https://posit-dev.github.io/brand-yml/) (Posit; Quarto 1.6.37 schema) | opt-in |
| `vale` | `generated/vale/` from [`voice:`](#voice-voice-in-brandyaml-optional) | Vale 3 styles and vocabularies | opt-in |
| `design-md` | `generated/DESIGN.md` | [DESIGN.md](https://github.com/google-labs-code/design.md/blob/main/docs/spec.md) (Google Labs) `alpha` | opt-in |

**`vale`** writes a Vale style named `Brand` and a vocabulary named `Brand` (it needs a `voice:` block; without one,
listing it is a config error). Each file is written only when the voice has something for it:

- `generated/vale/Brand/Banned.yml`: banned words with a `use`, as an `extends: substitution` rule (`swap: {word:
  use}`, `level: error`, `ignorecase: true`, message "Use '%s' instead of '%s' (brand voice).");
- `generated/vale/Brand/BannedWords.yml`: banned words without a `use`, as an `extends: existence` rule (`tokens:`,
  `level: error`, `ignorecase: true`);
- `generated/vale/config/vocabularies/Brand/accept.txt`: the `spellings`, one per line (Vale's `Vale.Terms` then
  flags other capitalisations, `Vale.Spelling` accepts them).

Vale reads each word as a regular expression, so regex characters are escaped (`e.g.` becomes `e\.g\.`). Vale has no
per-language scope, so the banned words of every language share one rule; a word banned in two languages is written
once, with the replacement of the first language in `languages:`. A Cyrillic banned word is matched too (CI runs the
export through Vale 3.30.0 with one, and the `design-md` export through `@google/design.md` 0.4.0). Use it from the app
repo's `.vale.ini`:

```ini
StylesPath = brand/generated/vale
MinAlertLevel = suggestion
Vocab = Brand

[*.md]
BasedOnStyles = Vale, Brand
```

`vale docs/` then reports `Brand.Banned` errors ("Use 'use' instead of 'utilize' (brand voice).").

```text
$ brandforge formats
dtcg  always on  W3C Design Tokens Format Module (DTCG) 2025.10
  outputs: generated/tokens.json
  Colour roles (light and dark), font families, self-hosted fonts and typed custom tokens.
  https://www.designtokens.org/tr/2025.10/format/
brand-yml  opt-in  brand.yml (Posit) Quarto 1.6.37 schema
  outputs: generated/_brand.yml
  Quarto and Shiny brand file: name, logos (light and dark), colour palette and theme, self-hosted fonts.
  https://posit-dev.github.io/brand-yml/
vale  opt-in  Vale styles and vocabularies 3
  outputs: generated/vale/Brand/Banned.yml, generated/vale/Brand/BannedWords.yml, generated/vale/config/vocabularies/Brand/accept.txt
  voice: banned words as error rules (substitution or existence) and the spellings as an accept vocabulary.
  https://vale.sh/docs/styles
design-md  opt-in  DESIGN.md (Google Labs) alpha
  outputs: generated/DESIGN.md
  Design system file for coding agents: colour, typography and motion tokens, plus voice and do's and don'ts.
  https://github.com/google-labs-code/design.md/blob/main/docs/spec.md
4 format(s), 3 opt-in (list them under `exports:` in brand.yaml)
```

`brand-yml` writes the `_brand.yml` that Quarto and Shiny read; point Quarto at it (`brand: brand/generated/_brand.yml`
in `_quarto.yml`) or copy it next to your project. Paths in it are relative to `generated/`. What it holds:

| brand.yaml | `_brand.yml` |
| --- | --- |
| `name` (default language) | `meta.name` (brand.yaml has no web address, so no `meta.link`) |
| still assets: small mark (else mark), mark, lockup (else mark) | `logo.small`, `logo.medium`, `logo.large`, each `{light, dark}` when a dark file exists, naming `logo.images` entries (`path`, `alt` = the name) |
| `roles.*.light` | `color.palette.<role>` (dark values are not exported: brand.yml has one colour set) |
| roles `ink`, `paper`, `primary`, `muted`, `surface-sunken`/`surface`, `success`, `info`, `warning`, `danger`, `primary-text` | `color.foreground`, `background`, `primary`, `secondary`, `tertiary`, `success`, `info`, `warning`, `danger`, `link`, naming the palette entry (the hex value when the role is named like a theme key) |
| `fonts.*.files` (self-hosted) | `typography.fonts` (`source: file`, one entry per family, `path`, `weight` 100 to 900, `style`) |
| font roles `body`/`sans`, `display`/`heading`, `mono`/`code` | `typography.base`, `headings`, `monospace` (`family`) |

Keys the kit cannot fill are left out. The tests compare the output byte for byte with recorded files; brand.yml's
published JSON Schema is vendored in `tests/fixtures/brand-yml/` (MIT, source and version in its `SOURCE.md`).

`design-md` writes `generated/DESIGN.md` for coding agents (Google Labs DESIGN.md, spec version `alpha`): YAML front
matter with the tokens, then Markdown sections in the spec's order. Copy or link it to the app repo's root. The first
front matter line is a YAML comment saying the file is generated.

| brand.yaml | `DESIGN.md` |
| --- | --- |
| `name`, `tagline` (default language) | `version: alpha`, `name`, `description`; `## Overview` adds mission and vision |
| `roles` | `colors`: a role with the same light and dark value at the top level, the others under `light` and `dark` (same names in both); `## Colors` lists each with its meaning |
| `fonts` | `typography.<role>` (`fontFamily`) and `<role>-<weight>` (`fontWeight`) per numeric weight of its files; `## Typography` gives the CSS stack, licence and file paths |
| `tokens.rounded`/`radius`/`radii`, `tokens.spacing`/`space` | `rounded`, `spacing` (px/em/rem; spacing also numbers), with `## Shapes` and `## Layout` |
| `tokens.motion`/`duration`/`durations` | `motion.<name>.duration` in ms, with `## Motion` |
| `pairs` | `components.<bg>-<fg>` (and `<bg>-<fg>-dark` when a role differs by mode) with `backgroundColor`/`textColor` as references (`{colors.<role>}` or `{colors.light.<role>}`/`{colors.dark.<role>}`), so `design.md lint` checks their contrast; `## Components` names each pair's kind, level and use |
| `voice:` | `## Voice & Content Strategy` (personality as "plain, not bland", spellings, banned words per language) and `## Do's and Don'ts` (`- Do:` / `- Don't:` lines); both left out without a `voice:` block |

A token value the spec cannot type is left out, and so is an empty category or section. The tests compare the file byte for
byte with recorded files; to check it against the spec, run `npx @google/design.md lint generated/DESIGN.md`.

`brandforge formats --json` prints `{"schema_version", "formats": [{"name", "spec", "spec_version", "url",
"always_on", "outputs", "note"}]}`.

Adding a format: a module in `crates/brandforge/src/exporters/` with a pure render function, an entry in
`formats::REGISTRY`, and its name in `model::EXPORT_NAMES` and in the `exports` enum of both
[JSON Schemas](#the-json-schemas). Every path it writes is relative, under `generated/` and listed in the entry's
`outputs`.

### Voice (`voice:` in brand.yaml, optional)

How the brand writes, as checkable rules (schema 1: top level; schema 2: `identity.voice`; `migrate` moves it). Tone
stays prose: write it in a `book.sections` file. Every part is optional:

```yaml
voice:
  personality:   # an adjective and the opposite it must not slide into, per language
    - {is: {en: plain, uk: простий}, not: {en: bland, uk: прісний}}
  do_dont:       # a rule as a pair of examples, per language
    - do: {en: Save your changes., uk: Збережіть зміни.}
      dont: {en: Your changes can be persisted by clicking here., uk: Ваші зміни можуть бути збережені натисканням тут.}
  banned:        # per language code; `use` is the replacement to suggest (optional)
    en:
      - {word: utilize, use: use}
      - {word: synergy}
  spellings: [Example Co]   # product names exactly as written
```

`personality[].is` and `.not` and `do_dont[].do` and `.dont` need a text for every language, like the other texts.
`banned` keys must be languages of the kit; a word listed twice in one language (ignoring case) is an error. No text,
word or spelling may be empty or start or end with a space, and a spelling may not repeat. The book shows a "Voice
rules" section (personality, do and don't, the banned words of the shown language, the spellings), and the
[`vale` export](#export-formats-exports-in-brandyaml-optional) turns the banned words and spellings into a Vale style.

### Browser extension icons (`generated/extension/`)

With a `mark` asset, `build` also writes the icon set of a Manifest V3 (Chrome, Firefox) extension. Each icon draws
the mark on a rounded plate in the `icons.background_role` colour, so it keeps an edge on light and dark toolbars;
the 16 to 32 px sizes use the `small-mark` when there is one.

| File | What it is |
| --- | --- |
| `icon-16.png`, `icon-32.png`, `icon-48.png`, `icon-128.png` | The extension icons; 128 px is the store icon (96 px art in 16 px transparent padding). |
| `action-16.png`, `action-24.png`, `action-32.png` | Toolbar button, the mark in the brand colour (the `primary` role). |
| `action-off-16.png`, `action-off-24.png`, `action-off-32.png` | The same in grey: not connected, or a page the extension does not serve (`chrome.action.setIcon`). |
| `wxt/icon/` | The same files in [WXT](https://wxt.dev)'s `public/icon/` layout (`16.png` ... `128.png`, `action-*.png`): copy the folder to `public/icon/`. |
| `extension-icons.json` | The `icons` and `action.default_icon` blocks to merge into `manifest.json`, with paths in that `icon/` folder. |

`check` adds the 16 px icon and action icon to the contrast report against a light (`#FFFFFF`) and a dark
(`#3C3C3C`) toolbar: an icon passes when its plate or one of its mark colours reaches 3:1 (WCAG 1.4.11). A failure is
the warning `extension-contrast` (an error under `--strict`). Store listing images are not built.

### README banner and social cards

`build` also writes a header for the app repo's README and the social preview images:

| File | What it is |
| --- | --- |
| `banner.svg`, `banner-dark.svg` | Transparent banner for GitHub's light and dark theme: the mark at left, the name (default language) and a smaller tagline. |
| `readme-header.md` | A `<picture>` that shows `banner-dark.svg` under `prefers-color-scheme: dark`, else `banner.svg`; paste it at the top of the README. |
| `png/social-1200x630.png`, `png/social-1280x640.png` | Opaque cards on the `icons.background_role` colour (Open Graph, and GitHub's social preview). |

The text is drawn as SVG paths, not `<text>`, so it looks the same without the font installed. The font is the first
`fonts` family (`sans` first, then the order in brand.yaml) with a `files` entry that exists in the kit, and of its
files the one with the weight closest to 600. Widths come from the font's advances and its GPOS `kern` pairs; there is
no other shaping (no ligatures, left to right only). Without a font file the banner and cards show the mark only, and
`check` warns `banner-no-font`; a character of the name or tagline the font lacks is drawn as an empty box, and
`check` warns `banner-glyph-missing`. The text colour is the `ink` role (else the `fg` of the first `text` pair): its light
value on `banner.svg` and the cards, its dark value on `banner-dark.svg`, where the mark also takes its dark colours.
`check` adds the text colour on GitHub's light (`#FFFFFF`) and dark (`#0D1117`) page to the contrast report; under
4.5:1 is the warning `banner-contrast`.

The sample kit ships a 16 KB subset of Inter SemiBold (`fonts/inter-semibold-subset.woff2`, OFL, licence in
`legal/OFL-Inter.txt`; Inter 4.1 by rsms, Latin, Latin-1 and Cyrillic) so its banner has text.

For animated and raster variants of this header, and what GitHub, PyPI, crates.io and npm show of it, see
[docs/readme-logo.md](docs/readme-logo.md).

### Logo lockup text

The text of a `form: lockup` master (and of its `dark_path` master) is drawn as paths too: `build` writes
`generated/<id>.svg` with `role="img"`, the master's label and title (added when it has none), and `resolve`, the book
and the dark and mono variants use that file. The font is chosen as for the banner, here by each element's
`font-weight`; the other attributes (`class`, `fill`, `transform`) stay on the path.

`check` warns and the master's `<text>` is kept as it is when there is no font file in the kit (`lockup-no-font`), the
font lacks a character (`lockup-glyph-missing`), or the text uses layout `build` does not draw
(`lockup-text-unsupported`): nested elements such as `<tspan>`, `x` or `font-size` that are not one number on the
`<text>` element, `letter-spacing`, `dx`, `style`, or text layout set on a parent element or in CSS (a CSS rule that selects `text` or `tspan` elements, such as
`text.t`, counts too: style the text by class alone). The master is never
changed, and its size budget is checked on the master.

### Terminal palette (`generated/terminal.json`)

`build` writes the colours for the brand's CLI tools. For every role and theme (`roles.<role>.light|dark`):

| Key | What it is |
| --- | --- |
| `truecolor` | `hex` (`#RRGGBB`) and the SGR parameters `fg` (`38;2;r;g;b`) and `bg` (`48;2;r;g;b`). |
| `xterm256` | The nearest fixed xterm-256 colour (indices 16-255: the cube and the grey ramp): `index`, `hex`, `fg` (`38;5;n`), `bg`. |
| `ansi16` | The nearest ANSI-16 colour by xterm's default values: `index`, `name`, `hex`, `fg` (30-37, 90-97). A hint only: every terminal theme redefines these. |
| `contrast` | The ratio on the assumed `dark` (`#1E1E1E`) and `light` (`#FFFFFF`) terminal backgrounds. |

"Nearest" is the smallest CIEDE2000 distance (the same one as the colour-vision check), ties to the lower index. The
file also lists `backgrounds`, `distance`, `text_roles` and a `no_color` field.

`check` reads every text role (a role used as `fg` of a `kind: text` pair) in both themes on both terminal
backgrounds; a value under 4.5:1 on both is unreadable in any terminal: the error `terminal-contrast`. The contrast
report shows one row per role and theme (the better background) with both ratios.

**`NO_COLOR`.** A tool must print no colour when the `NO_COLOR` environment variable is set and not empty
([no-color.org](https://no-color.org)). A minimal consumer:

```python
import json
import os
import sys

palette = json.load(open("brand/generated/terminal.json", encoding="utf-8"))


def paint(text: str, role: str, theme: str = "dark") -> str:
    if os.environ.get("NO_COLOR") or not sys.stdout.isatty():
        return text
    colour = palette["roles"][role][theme]
    truecolor = os.environ.get("COLORTERM") in {"truecolor", "24bit"}
    sgr = colour["truecolor"]["fg"] if truecolor else colour["xterm256"]["fg"]
    return f"\x1b[{sgr}m{text}\x1b[0m"


print(paint("Done", "primary"))
```

`book` shows every asset on light and dark, circle and rounded crops at 16/32/64 px, colour roles and contrast ratios,
typography, the brand texts, the animation with a replay button, and the resolver's picks. Language (from `brand.yaml`,
hidden when there is one) and theme (Light, Dark, System) are compact icon menus (Enter, Space or the arrow keys open
them; arrows, Home and End move; Esc closes and returns focus; 40 px targets, 44 px on touch), remembered in
`localStorage`, and settable by URL hash such as `#dark,en`. A print button falls back to a hint when the viewer blocks
printing; the print layout is light, shows the end frame of every animation and keeps cards whole.

### Brand-book sections (`book:` in brand.yaml)

All optional and per language: `story` (naming rationale), `candidates` (assets with a note), `usage` (clear space,
minimum sizes, do and don't examples; a rule's `background` is a colour role, and an unquoted `on:` key is read as the
same), `downloads` (files, with data URIs in fragments), custom `sections` read from per-language `book/*.md` files
(a safe Markdown subset), and `footer`. `audience: client` makes a client-facing book: no generated footer, no
developer sections (fallback picks, file list) and no file paths on cards.

### Animation (`animation:` on an asset)

`build` writes `generated/<id>.svg` from the still master plus presets: `draw-in`, `fade`, `settle-rotate`, `spin`
(direction, speed, spin-up, settle, end), `pulse`, replay on hover or focus, and a total duration. Targets are `#id` or
`.class` inside the master. Every effect sits inside `@media (prefers-reduced-motion: no-preference)`, so reduced motion
shows the still frame. `generated/brandforge-animate.js` is a small loader that replays an animation inside an `<img>`.
`check` reports a missing reduced-motion block (`reduced-motion-unguarded`) and unknown targets (`animation-invalid`).
A reduce block that starts only opacity animations (a fade or a pulse) is allowed: it is not motion.
`draw-fill` draws an outline, fades the fill in, then fades the outline out (the target needs `stroke`, `stroke-width`
and `stroke-opacity="0"`, and ends on the still). An asset's optional `note:` says where it is used.

#### Sequences: `fade-out`, `slide`, `colour`, `back`, `loop`

These presets share one timeline per target, so several parts on the same target follow each other (light, hold, leave).
Between two parts the value holds; where the next one starts from another value, it jumps. `duration` of the animation
is the whole timeline, and a part without its own `duration` runs to its end.

| Preset or option | Does | Fields (defaults) |
| --- | --- | --- |
| `fade` | opacity up to 1 | `opacity`: start at (0) |
| `fade-out` | opacity down from 1 | `opacity`: end at (0) |
| `slide` | moves between two offsets | `from_offset`, `to_offset`: `[x, y]` in viewBox units (`[0, 0]`); one is needed |
| `colour` | changes `fill` and `stroke` | `from_colour`, `to_colour`: `#RRGGBB` (the element's own); one is needed |
| `back: true` | there in the first half, back in the second | on the four presets above |
| `loop: true` | repeats the whole timeline for ever | on the animation; only the four presets above, no `replay` |

- **The master is the still frame** unless the animation picks another with `still` (below). To bring in another element
  (a check mark for the parts), put it in the master with `opacity="0"` and `fade` it in while the others `fade-out`.
- Without `loop` the animation stays on the last value of each timeline: make it match the master.
- `colour` needs a hex `fill` or `stroke` attribute on the targeted element itself. Make a grey start colour a role, so
  the dark variant remaps it.
- Use one selector per element: two selectors that match the same element are refused.
- Put `ease: "cubic-bezier(.3,1.5,.6,1)"` on a `slide` for an overshoot.

#### The still frame: `still`

`still: end` or `still: <seconds>` on an animation picks what is shown under reduced motion and wherever nothing
animates, so a "passed" animation can show its check without a second master:

```yaml
animation:
  duration: 3.2
  still: 2.9        # or: end (the state at `duration`)
  parts: [...]
```

`build` writes that moment as plain CSS rules in the animated SVG, outside any media query; the animation overrides them
while it runs. Without `still` the output is unchanged. Opacity and colour are widely supported; a still that needs
`translate`, `rotate` or `scale` needs a renderer with CSS transforms (browsers have them). PNG, ICO and favicon exports
are still made from the master.

#### Reviewing motion: `brandforge frames`

`brandforge frames <dir> [--out brandforge-frames] [--count 12]` writes `<out>/<asset id>.html` for every asset with an
`animation:`: frames at even times (a loop leaves out its end, which equals its start) and the still frame. Each page is
self-contained, with no script; the browser draws each frame from the animation paused at that time.

[examples/motion](examples/motion/) has a synthetic master and five declarations: an opening, a loading wave, a run
that ends in a check mark, and a passed and a failed progress.

The book's Animation section lists every `animated: true` asset in its own large cell (light and dark `<img>`s, so the
CSS of one animation cannot touch another), with its note, whether it plays once or loops, its size, and a Replay button
named after the asset in both languages. Each animation plays once when scrolled into view. Under reduced motion the
cell shows the still end frame and a note; Replay then plays a short, single run. The fragment carries one small inline
script (no network, no namespace use); print and `#still` show the end frame.

### Explorations (`development:` in brand.yaml, optional)

Open brand choices as data in git: a name, a mark, a colour still being weighed. `brandforge book` shows them in a
second tab, "Explorations" (a `tablist`; arrows, Home and End move; `#dev` or `#explorations` in the URL opens it; `book.development_label: {en: ..., uk: ...}` renames it; the language switch
applies to titles and comments). The Brand tab is unchanged, and print shows only the Brand tab. A book with
`audience: client` hides the tab unless `book.show_development: true`. The embeddable fragment has no tab.

```yaml
development:
  items:
    - id: mark-tail
      title: {uk: Хвостик знака, en: Mark tail curl}   # one text per language
      kind: mark          # name | mark | lockup | colour | type | image | animation | copy
      status: exploring   # idea | exploring | candidate | chosen | rejected
      pick: round         # optional: the leading variant, marked in the book
      became: mark        # only for status chosen, and then required: the asset id it became
      variants:           # exactly one of path (an .svg, .png or .jpg in the kit) | colours (name: "#hex") | text
        - {id: round, label: Round, author: Ana, date: "2026-11-20", path: dev/round.svg}
      comments:           # text is at most 2000 characters; a string, or one text per language
        - {id: c1, author: Bo, date: "2026-11-21", text: Reads better at 16 px.}
        - {id: c2, author: Ana, date: "2026-11-22", reply_to: c1, text: Agreed.}
```

Items are grouped by status with counts. Each variant is shown on a light and a dark background by the same renderer as
the asset cells (an animated SVG keeps its own reduced-motion guard), with author, date and a pick marker. Filter chips
(kind, status) narrow the list when script runs; without script both tabs are shown one after the other. `check` fails
on an unknown status or kind, a comment without a date, a `chosen` item with no `became` (or an unknown asset), a
duplicate id, an unknown `pick` or `reply_to`, and a variant file that is missing, leaves the kit, is not an SVG, PNG or
JPG, or is an SVG that animates without a `prefers-reduced-motion` guard. A PNG or JPG (an original drawing, say) is
embedded as it is, so it looks the same on both backgrounds and keeps its metadata (strip location data from a photo
before adding it); its `label` is the alt text.

Edit it by hand or with helpers that rewrite only this block (order kept, the rest of the file untouched, the whole
file validated before it is written):

```console
$ brandforge dev add-item brand --kind mark --title "Mark tail curl" --status idea mark-tail
$ brandforge dev add-variant brand mark-tail round --label Round --author Ana --path dev/round.svg --pick
$ brandforge dev comment brand mark-tail --author Bo --text "Reads better at 16 px." --reply-to c1
$ brandforge dev set-status brand mark-tail chosen --became mark
```

`dev sketch` drafts mark candidates from a brief: 1 to 3 letters, a tile shape and a palette of role names or `#RRGGBB`
colours.

```console
$ brandforge dev sketch brand monogram --letters EO --author Ana --shape hexagon --palette primary,paper,accent
```

It writes three SVGs (solid tile, outlined tile, tile with a bar) to `brand/dev/monogram/`, adds them as variants of the
`monogram` item and writes `brand/dev/monogram/sheet.html`, a contact sheet on light and dark at 128, 32 and 16 px. The
letters are outlines of the Inter semibold subset built into the binary (OFL). The same brief writes the same bytes.

A sample block is in [`examples/development.yaml`](examples/development.yaml).

### Colour overrides, dark masters, extra tokens

- Roles that share a light value but differ in dark give a `colour-map-ambiguous` warning; the first role wins. Settle
  it with `colour_map: {"#0F766E": primary}` (hex or role to hex or role) at the top level or per asset
  (`assets[].colour_map`).
- `assets[].dark_path: masters/mark-night.svg` uses a hand-made dark master instead of a remap.
- `check` warns `dark-look` when the mark's background tile (a first shape at least 80% of the viewBox with something
  drawn on it) turns from dark to light, or back, in the remapped dark variant (contrast between the two colours 3:1 or
  more). Keep the tile with `colour_map: {"#0F766E": "#0F766E"}` on the asset, give a `dark_path` master, or accept
  the change with `assets[].accept_dark_look: true`.
- `tokens:` holds non-colour tokens, for example `radius: {sm: 4px}` and `weight: {bold: 700}`. A group name starts
  with a letter; a token name inside it may start with a digit (`space: {"1": 4px}`, `text: {2xl: 2.25rem}`; quote a
  bare number in YAML). They become `--radius-sm: 4px;` in `tokens.css` and a `radius` group in `tokens.json`. `tokens.json` is valid W3C DTCG 2025.10:
  colours are colour objects (`{colorSpace: srgb, components, hex}`), and a custom value gets a `$type` (`4px` and `1rem`
  are `dimension`, `200ms` and `1s` are `duration`, a bare number is `number`). A value no DTCG type fits (for example a
  shadow string) stays in `tokens.css` only.

### Artwork licence and trademark (`legal:` in brand.yaml)

Copyright on the logo files and the trademark in the name are two layers; `legal:` records both.

```yaml
legal:
  owner: Example Co
  artwork_license: LicenseRef-All-Rights-Reserved   # an SPDX id (CC-BY-4.0) or LicenseRef-<name>
  license_file: legal/all-rights-reserved.txt       # the text of a LicenseRef- licence, inside the kit
  assets: {mark: {artwork_license: CC-BY-4.0}}      # optional per-asset override
  trademark: {en: "...", uk: "..."}                 # notice per language
```

`check` warns `licence-missing` without a `legal:` block (so `--strict` fails) and errors `licence-text-missing` when
a `LicenseRef-` licence has no text file in the kit. `build` writes `generated/REUSE.snippet.toml`
(`[[annotations]]` for the masters and `brand/generated/**`; paste it below `version = 1` in the repo's `REUSE.toml`,
and put each `LicenseRef-` text at `LICENSES/<id>.txt`). The book gets a "Use of the name and logo" section.

### Self-hosted fonts (`fonts:` in brand.yaml)

```yaml
required_chars: null          # optional; default: Latin letters, the Ukrainian alphabet (ґ є і ї) and the apostrophe ’
fonts:
  sans:
    family: Example Sans
    fallback: [system-ui, sans-serif]
    license: OFL-1.1
    license_file: fonts/OFL.txt   # relative to the kit; required by `check` for an OFL font that has files
    required_chars: null          # optional per-font override
    files:
      - path: fonts/ExampleSans-Regular.woff2   # relative to the kit, woff2 only
        weight: 400                              # a number, or a range such as "100 900" for a variable font
        style: normal                            # normal | italic
        unicode_range: "U+0000-00FF, U+0131"     # optional; also limits the glyph check to that range
```

- `build` writes one `@font-face` per file into `generated/tokens.css` (`font-display: swap`) and a `fonts` group into
  `tokens.json`: each font is a `fontFamily` token (`$value: [family]`) whose `$extensions["dev.brandforge"]` holds the
  files (`path` relative to the kit, `url` relative to `generated/`) and the licence.
- Path rule: the url is `../<path>`, relative to `tokens.css`. It works when `tokens.css` is served next to the kit
  (`brand/generated/tokens.css` with `brand/fonts/...`). If you copy `tokens.css` elsewhere, copy the `fonts/` folder
  so that `../fonts/` still resolves from it, or serve both under one prefix.
- `book` embeds the files as base64 `data:` URIs (the book stays one file, no network) and prints the embedded
  size; base64 makes the page about a third larger than the files. Keep the files subsetted.
- `check` reports `font-file-missing`, `font-not-woff2`, `font-license-missing`, `font-glyphs-missing` (per file, with
  the missing characters; each file is checked only against its `unicode_range`) and `font-unreadable`.

### Embedding the brand book in another document

`brandforge book <dir> --fragment book.html [--lang-attr lang] [--theme-attr data-theme]` writes one
`<section class="bk-book">` and nothing else:

- All CSS is inside the section and scoped under `.bk-book` (host-state selectors such as `:root[data-theme=dark]`
  stay in front of it); there is no `html`, `head`, `body` or global selector, no script and no switcher.
- Images are inline SVG or `data:` URIs; nothing loads from the network. Section ids are prefixed `bk-`.
- The host picks the theme with `data-theme="light|dark"` on `:root` (without it the system colour scheme applies) and
  the language with `lang` on any ancestor, for example `<html lang="uk">`. Text is rendered for every language and
  the host's attributes pick one. The attribute names are configurable with the two options above.
- It prints cleanly, and the same input gives the same bytes.

### A folio fragment (an overview's Brand tab)

`brandforge book <dir> --folio <page-folder> [--id brand]` writes the pair that
folio (the overview page builder) includes with `- include: {id: brand}` (manifest `folio_fragment: 1`):

- `brand.fragment.html`: one `<section class="bk-book" id="brand-book">`, no `<style>`, no script (so no Replay
  buttons), every id prefixed `brand-`, headings from `h3` down (the tab holds the `h2`), language spans with
  `data-lang` and `lang`. It has no "Files" section (the list of kit files); the brand book and `--fragment` keep it.
  Every section with an id also carries `class="bk-book"`, so a `sections:` include of single ones keeps its styles.
- `brand.tokens.css`: the scoped CSS. `brand.fragment.json`: languages, titles, the sections with their titles, the
  fonts by SHA-256 (folio writes one `@font-face` per file) and the sources by SHA-256 (`brand.yaml`, the masters, the
  book section files, the fonts), so folio reports a stale fragment after an edit.
- Paths are relative to the page folder and may not leave it. Put the page folder above the kit (for example the repo
  root with the kit in `brand/`): a font outside it is copied to `fonts/`, a source outside it is not listed (a note
  says so). A font is listed with its weight (one number, or `"100 900"` for a variable font) and, when the file has
  one, its `unicode_range`, so subset files of one weight do not overlap. This needs a folio that reads
  `unicode_range`: an older one refuses the manifest.
- Only files whose bytes change are written.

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

## Resolver

`resolve` is a pure function (`brandforge.assets.resolve`). Forms fall back as animated, still, mark; avatar (circle-safe),
mark; favicon, small-mark, mark; maskable has no fallback. At 24 px or less a mark prefers the small mark. Under reduced
motion animated files are skipped. Test vectors for other implementations: `tests/data/resolve-vectors.json`.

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

## Development

`just q-check` is the gate: `just q-rust` (cargo fmt, clippy and the tests of the workspace). CI runs the same checks
on every pull request (the `gate` and `rust` jobs), and a daily `nightly` workflow repeats the whole gate on `main`.
Once per clone, `prek install` adds the commit hooks. See [AGENTS.md](AGENTS.md) and
[ARCHITECTURE.md](ARCHITECTURE.md).

`tests/golden/` freezes the outputs of the sample kit: text files byte-exact, PNG as a committed file plus a hash of
its decoded RGBA pixels, ICO as directory entries plus a hash per embedded image (`sample-kit.meta.json`). The corpus
is the recorded output of the former Python reference; change it only with a reviewed diff.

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
