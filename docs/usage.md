# Usage

What the commands do with a kit. Installing is in the [README](../README.md); the keys of `brand.yaml` are
in [configuration](configuration.md).

## Commands

| Command | What it does |
| --- | --- |
| `brandforge init <dir> [--from <app>] [--from-image <png> [--name <name>]]` | Creates `<dir>/brand/` with a sample `brand.yaml` and master SVGs; `--from` guesses name, colours and masters from an existing app (favicon, logo, manifest, `index.html`) and prints what it guessed; `--from-image` takes the dominant colours of a raster logo as roles (AA pairs adjusted until they pass) and writes draft masters (traced with `vtracer` or `potrace` when on `PATH`, else a placeholder). |
| `brandforge init <dir> --light --name <name> --tagline <text> --colour <#RRGGBB> [--letters <AB>] [--shape <s>] [--profile <p>]` | Creates a [light kit](configuration.md#light-kit-mark-in-brandyaml-optional) for a tool or library without a designer: one small `brand.yaml`, no drawings. `build` makes the mark, the wordmark, the favicon and the README header from it. |
| `brandforge init <dir> --light --family <file> …` | A light kit of a [family](configuration.md#family-kits-extends-in-brandyaml-optional): only its name, tagline, letters and shape. |
| `brandforge init <dir> --light --preview …` | One offline page with colour and shape options; writes no kit. |
| `brandforge family-update <dir> --from <file> [--dry-run]` | Brings the copied family file up to date and prints the diff. |
| `brandforge upgrade <dir> [--dry-run]` | Turns a light kit into a [full one](configuration.md#from-light-to-full); the mark looks the same. |
| `brandforge check <dir> [--json] [--strict]` | Validates the kit. Exit 0 ok, 1 findings, 2 no kit or bad usage. |
| `brandforge build <dir> [--check \| --install]` | Writes `brand/generated/`; `--install` also writes the [installed copies](configuration.md#installed-copies-install-in-brandyaml-optional). A second run changes nothing; `--check` lists stale files and copies. |
| `brandforge book <dir> [--out F] [--fragment F] [--folio D]` | Writes the brand book: `brand/generated/brand-book.html` (kept by `build` and ignored by `check`), or `--out F` elsewhere, or an embeddable fragment with `--fragment F`, or a [folio fragment pair](usage.md#a-folio-fragment-an-overviews-brand-tab) into the page folder `D`. |
| `brandforge migrate <dir> [--dry-run] [--json]` | Rewrites `brand.yaml` from schema 1 to the grouped [schema 2](configuration.md#schema-2-pre-release) (pre-release). `--dry-run` prints the diff and writes nothing; the result is proven to read back as the same brand before it is written; YAML comments are not carried over (the old file is in git). A schema-2 file is left alone. Exit 0 ok, 1 not migratable, 2 no kit. |
| `brandforge dev add-item\|add-variant\|comment\|set-status\|sketch <dir> ...` | Edits the `development:` block of `brand.yaml` ([Explorations](configuration.md#explorations-development-in-brandyaml-optional)). |
| `brandforge report <registry> [--repos-root D] [--json]` | Read-only. Lists the repos of a registry (a directory with `work.yaml` / `personal.yaml`, or one YAML file) with each kit's [profile](configuration.md#kit-profile-profile-in-brandyaml), status, missing must-have forms and files for that profile, stale files, marks that look the same, and a summary line. |
| `brandforge frames <dir> [--out D] [--count N]` | Writes one [frame sheet](configuration.md#reviewing-motion-brandforge-frames) per animation, to review motion. |
| `brandforge readme-logo <dir> [--check]` | Writes the [README logo set](readme-logo.md) into `brand/readme-logo/` and checks it; `--repo`/`--tag` print tag-pinned URLs for package registries. |
| `brandforge resolve <form> <size> <theme> [--reduced-motion] [--dir D] [--json]` | Prints the file to show. |
| `brandforge formats [--json]` | Read-only, needs no kit. Lists every [export format](configuration.md#export-formats-exports-in-brandyaml-optional): name, spec and version, always on or opt-in, output files, a note. |
| `brandforge agent-help` | Prints a plain-text page for AI agents: commands, flags, exit codes, the `--json` shapes ([Use with AI agents](#use-with-ai-agents)). |

`generated/manifest.json` records the brandforge version that built it. A `build` over the output of another version
says so and lists the generated files the previous build did not make (`new <path>`), so they can be adopted or
committed.

## Adopting brandforge in an app

1. `brandforge init . --from .` bootstraps `brand/` from the app's favicon, logo, manifest and theme colour and prints
   what it guessed; review `brand/brand.yaml` (texts, fonts, pairs).
2. `brandforge check .` until it is clean (`--strict` in CI).
3. `brandforge build .` and commit `brand/generated/`.
4. Wire it in: link `brand/generated/tokens.css` (or import it from your CSS), point the favicon and manifest icons at
   `brand/generated/favicon.svg`, `favicon.ico` and `png/`, and set `<meta name="theme-color">` from the primary role.
5. Gate line for the app's `justfile` or CI: `brandforge check . --strict && brandforge build . --check`.
6. `brandforge report <registry>` shows which repos of a registry still have no kit.

## Docker

The image holds the Rust binary built from the locked dependencies, runs as a non-root user, and takes the base images
by digest. It runs `brandforge <command>` on a mounted directory.

```bash
just docker-build                      # DOCKER_BUILDKIT=1 docker build -t brandforge:local .
just docker-run build .                # docker run --rm -v "$PWD:/work" -w /work brandforge:local build .
docker run --rm --user "$(id -u):$(id -g)" -v "$PWD:/work" -w /work brandforge:local check . --strict
```

Pass `--user` so the generated files belong to you. Bump the base-image digests in the `Dockerfile` on purpose
(`docker buildx imagetools inspect <tag>`); the resvg version is the one pinned in `crates/brandforge/Cargo.toml`.

## What `check` covers

`check` covers: strict schema, WCAG 2.2 AA/AAA contrast of the declared pairs in light and dark, every asset exists,
SVG size budget, no external URLs, scripts or `foreignObject`, colours that are not roles, maskable and circle-safe
geometry (a warning when a transform or text makes it unverifiable), a `prefers-reduced-motion` block in animated SVGs,
a colour-vision check, and stale generated files.

A master may adapt itself with its own `@media (prefers-color-scheme: dark)` block. Colours in that block must be some
role's `dark` value (`svg-colour-not-a-role` names the others); the rest of the master uses `light` values. The dark
variant `build` writes keeps the block as written and remaps only the rest.

## What `build` writes

`build` writes: `tokens.css` (`:root`, `prefers-color-scheme`, `[data-theme]`), `tokens.json` (DTCG; plus any
[`exports:`](configuration.md#export-formats-exports-in-brandyaml-optional) formats), `*-dark.svg`,
`*-mono.svg` (`currentColor`), `favicon.svg` (adapts to the colour scheme), `terminal.json` (below), `manifest.json`, the PNG sizes
(favicon 16/32/48, apple-touch 180, icon 192/512, maskable 512, avatar 400/1024) and `favicon.ico`.

## Browser extension icons (`generated/extension/`)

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

## README banner and social cards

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
[docs/readme-logo.md](readme-logo.md).

## Logo lockup text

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

## Terminal palette (`generated/terminal.json`)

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

**Mark and favicon on paper (house rules).** `check` also looks at the best colour of the mark and of the favicon on
the `paper` role, light and dark. WCAG exempts logos, so both limits of `mark-contrast` are our own:

| Best colour against the paper | Finding | Why this limit |
| --- | --- | --- |
| under 1.5:1 | error: practically invisible | a mark at 1.02:1 on white passed `check` before this rule |
| 1.5:1 to under 3:1 | warning: hard to see | marks that look good measured 2.47:1 (a red plate on near-black) and 2.49:1 (a pastel ring on cream) |
| 3:1 and up | none | |

`--strict` turns the warning into a failure too. A kit without a `paper` role gets the warning `mark-contrast-none`.

A mark or favicon that draws nothing visible is the error `mark-contrast` ("it is blank"), with or without a `paper`
role: empty, fully transparent, hidden, off the canvas, or a speck with less paint than 4 opaque pixels when rendered
at 32 px. An animated drawing (SMIL or `@keyframes`) whose still frame shows nothing gets the "not judged" note instead.

Only what is really painted counts, as the renderer resolves it: a shape without a `fill` is black; masks, clip
paths, unused definitions and nearly transparent shapes do not count; in dark mode the master's own dark rules
replace the light ones. When a colour is not all known (`var()`, `currentColor` with no `color`, a filter, a
pattern, an image or live text), the drawing gets the note `mark-contrast-none` ("not judged"), which `--strict`
does not fail on.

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

## The brand book

`book` shows every asset on light and dark, circle and rounded crops at 16/32/64 px, colour roles and contrast ratios,
typography, the brand texts, the animation with a replay button, and the resolver's picks. Language (from `brand.yaml`,
hidden when there is one) and theme (Light, Dark, System) are compact icon menus (Enter, Space or the arrow keys open
them; arrows, Home and End move; Esc closes and returns focus; 40 px targets, 44 px on touch), remembered in
`localStorage`, and settable by URL hash such as `#dark,en`. A print button falls back to a hint when the viewer blocks
printing; the print layout is light, shows the end frame of every animation and keeps cards whole.

## Embedding the brand book in another document

`brandforge book <dir> --fragment book.html [--lang-attr lang] [--theme-attr data-theme]` writes one
`<section class="bk-book">` and nothing else:

- All CSS is inside the section and scoped under `.bk-book` (host-state selectors such as `:root[data-theme=dark]`
  stay in front of it); there is no `html`, `head`, `body` or global selector and no switcher. A kit with animations adds one small `<script>` that\n  replays them; there is no other script.
- Images are inline SVG or `data:` URIs; nothing loads from the network. Section ids are prefixed `bk-`.
- The host picks the theme with `data-theme="light|dark"` on `:root` (without it the system colour scheme applies) and
  the language with `lang` on any ancestor, for example `<html lang="uk">`. Text is rendered for every language and
  the host's attributes pick one. The attribute names are configurable with the two options above.
- It prints cleanly, and the same input gives the same bytes.

## A folio fragment (an overview's Brand tab)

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

## Resolver

`resolve` is a pure function (`brandforge::assets::resolve` in `crates/brandforge/src/assets.rs`). Forms fall back as
animated, still, mark; avatar (circle-safe), mark; favicon, small-mark, mark; maskable has no fallback. At 24 px or less
a mark prefers the small mark. Under reduced motion animated files are skipped. Test vectors for other implementations:
`tests/data/resolve-vectors.json`.

## Use with AI agents

brandforge ships what a coding agent needs: one skill, [skills/brandforge/SKILL.md](../skills/brandforge/SKILL.md) (Agent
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
itself: the user does (see Install in the [README](../README.md)).
