# brandforge

Check and build the brand files of an app from one `brand.yaml` and a few master SVGs: colour tokens for light and
dark, SVG variants, favicon, PNG/ICO icons, a contrast report, and a one-file brand book page.

Status: v0.2 (private). Python 3.14, [uv](https://docs.astral.sh/uv/), Typer.

## Install

```bash
uv tool install git+ssh://git@github.com/evocaslab/brandforge.git   # or: uv sync in a clone, then `uv run brandforge`
```

PNG and ICO files need [resvg](https://github.com/linebender/resvg) on `PATH`, in `~/.cargo/bin`, or at
`BRANDKIT_RESVG=/path/to/resvg` (`cargo install --locked resvg`, or a release binary). Without it `build` still writes
everything else and says so. For a pinned, reproducible toolchain use the Docker image below.

### Docker

The image holds a pinned resvg (built with `cargo install --locked`), the locked Python dependencies and brandforge, runs
as a non-root user, and takes the base images by digest. It runs `brandforge <command>` on a mounted directory.

```bash
just docker-build                      # DOCKER_BUILDKIT=1 docker build -t brandforge:local .
just docker-run build .                # docker run --rm -v "$PWD:/work" -w /work brandforge:local build .
docker run --rm --user "$(id -u):$(id -g)" -v "$PWD:/work" -w /work brandforge:local check . --strict
```

Pass `--user` so the generated files belong to you. Bump `RESVG_VERSION` and the base-image digests in the `Dockerfile`
on purpose (`docker buildx imagetools inspect <tag>`).

## Commands

| Command | What it does |
| --- | --- |
| `brandforge init <dir> [--from <app>]` | Creates `<dir>/brand/` with a sample `brand.yaml` and master SVGs; `--from` guesses name, colours and masters from an existing app (favicon, logo, manifest, `index.html`) and prints what it guessed. |
| `brandforge check <dir> [--json] [--strict]` | Validates the kit. Exit 0 ok, 1 findings, 2 no kit or bad usage. |
| `brandforge build <dir> [--check]` | Writes `brand/generated/`. A second run changes nothing; `--check` lists stale files. |
| `brandforge book <dir> [--out F] [--fragment F]` | Writes the brand book: `brand/generated/brand-book.html` (kept by `build` and ignored by `check`), or `--out F` elsewhere, or an embeddable fragment with `--fragment F`. |
| `brandforge dev add-item\|add-variant\|comment\|set-status <dir> ...` | Edits the `development:` block of `brand.yaml` ([In development](#in-development-development-in-brandyaml-optional)). |
| `brandforge report <registry> [--repos-root D] [--json]` | Read-only. Lists the repos of an HQ registry (`work.yaml`, `personal.yaml`) with their kit status, missing must-have files, stale files, and a summary line. |
| `brandforge resolve <form> <size> <theme> [--reduced-motion] [--dir D] [--json]` | Prints the file to show. |

`check` covers: strict schema, WCAG 2.2 AA/AAA contrast of the declared pairs in light and dark, every asset exists,
SVG size budget, no external URLs, scripts or `foreignObject`, colours that are not roles, maskable and circle-safe
geometry (a warning when a transform or text makes it unverifiable), a `prefers-reduced-motion` block in animated SVGs,
a colour-vision check, and stale generated files.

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

`build` writes: `tokens.css` (`:root`, `prefers-color-scheme`, `[data-theme]`), `tokens.json` (DTCG), `*-dark.svg`,
`*-mono.svg` (`currentColor`), `favicon.svg` (adapts to the colour scheme), `manifest.json`, and with resvg the PNG sizes
(favicon 16/32/48, apple-touch 180, icon 192/512, maskable 512, avatar 400/1024) and `favicon.ico`.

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

The book's Animation section lists every `animated: true` asset in its own large cell (light and dark `<img>`s, so the
CSS of one animation cannot touch another), with its note, whether it plays once or loops, its size, and a Replay button
named after the asset in both languages. Each animation plays once when scrolled into view. Under reduced motion the
cell shows the still end frame and a note; Replay then plays a short, single run. The fragment carries one small inline
script (no network, no namespace use); print and `#still` show the end frame.

### In development (`development:` in brand.yaml, optional)

Open brand choices as data in git: a name, a mark, a colour still being weighed. `brandforge book` shows them in a
second tab, "In development" (a `tablist`; arrows, Home and End move; `#dev` in the URL opens it; the language switch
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
      variants:           # exactly one of path (an .svg in the kit) | colours (name: "#hex") | text
        - {id: round, label: Round, author: Ana, date: "2026-11-20", path: dev/round.svg}
      comments:           # text is at most 2000 characters; a string, or one text per language
        - {id: c1, author: Bo, date: "2026-11-21", text: Reads better at 16 px.}
        - {id: c2, author: Ana, date: "2026-11-22", reply_to: c1, text: Agreed.}
```

Items are grouped by status with counts. Each variant is shown on a light and a dark background by the same renderer as
the asset cells (an animated SVG keeps its own reduced-motion guard), with author, date and a pick marker. Filter chips
(kind, status) narrow the list when script runs; without script both tabs are shown one after the other. `check` fails
on an unknown status or kind, a comment without a date, a `chosen` item with no `became` (or an unknown asset), a
duplicate id, an unknown `pick` or `reply_to`, and a variant file that is missing, not an SVG, or animates without a
`prefers-reduced-motion` guard.

Edit it by hand or with helpers that rewrite only this block (order kept, the rest of the file untouched, the whole
file validated before it is written):

```console
$ brandforge dev add-item brand --kind mark --title "Mark tail curl" --status idea mark-tail
$ brandforge dev add-variant brand mark-tail round --label Round --author Ana --path dev/round.svg --pick
$ brandforge dev comment brand mark-tail --author Bo --text "Reads better at 16 px." --reply-to c1
$ brandforge dev set-status brand mark-tail chosen --became mark
```

A sample block for the Mentalang kit is in `examples/mentalang-development.yaml`.

### Colour overrides, dark masters, extra tokens

- Roles that share a light value but differ in dark give a `colour-map-ambiguous` warning; the first role wins. Settle
  it with `colour_map: {"#0F766E": primary}` (hex or role to hex or role) at the top level or per asset
  (`assets[].colour_map`).
- `assets[].dark_path: masters/mark-night.svg` uses a hand-made dark master instead of a remap.
- `tokens:` holds non-colour tokens, for example `radius: {sm: 4px}` and `weight: {bold: 700}`. They become
  `--radius-sm: 4px;` in `tokens.css` and a `radius` group in `tokens.json`. `tokens.json` is valid W3C DTCG 2025.10:
  colours are colour objects (`{colorSpace: srgb, components, hex}`), and a custom value gets a `$type` (`4px` and `1rem`
  are `dimension`, `200ms` and `1s` are `duration`, a bare number is `number`). A value no DTCG type fits (for example a
  shadow string) stays in `tokens.css` only.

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

## Adopting brandforge in an app

1. `brandforge init . --from .` bootstraps `brand/` from the app's favicon, logo, manifest and theme colour and prints
   what it guessed; review `brand/brand.yaml` (texts, fonts, pairs).
2. `brandforge check .` until it is clean (`--strict` in CI).
3. `brandforge build .` and commit `brand/generated/`.
4. Wire it in: link `brand/generated/tokens.css` (or import it from your CSS), point the favicon and manifest icons at
   `brand/generated/favicon.svg`, `favicon.ico` and `png/`, and set `<meta name="theme-color">` from the primary role.
5. Gate line for the app's `justfile` or CI: `brandforge check . --strict && brandforge build . --check`.
6. `brandforge report ~/dev/hq/registry` shows which apps still have no kit.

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

## Development

`just q-check` runs format check, ruff, basedpyright and pytest with coverage. See [AGENTS.md](AGENTS.md).

`tests/golden/` freezes the outputs of the sample kit: text files byte-exact, PNG as a committed file plus a hash of
its decoded RGBA pixels, ICO as directory entries plus a hash per embedded image, and the resvg version used
(`sample-kit.meta.json`, now 0.45.1, the version of the Docker image). The PNG/ICO test is skipped, with a reason, when
resvg is absent or another version. `just q-golden-refresh` rewrites the corpus (needs resvg); review the diff.

## Needs

Generated from `needs.yaml` (`scripts/needs.py render`).

<!-- needs:begin (generated by scripts/needs.py render; do not edit) -->
| Need | Contexts | Level | Why |
| --- | --- | --- | --- |
| `git` (tool) | develop, ci | required | version control |
| `uv` (tool) | develop, ci | required | runs scripts/needs.py and the other uv scripts |
| `prek` (tool) | develop, ci | required | runs the quality gate hooks |
| `gh` (tool) | develop, release | optional | pull requests, issues and releases |
| `node` (tool) | develop, ci | optional | markdownlint for the docs |
<!-- needs:end -->
