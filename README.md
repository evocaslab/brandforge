# brandkit

Check and build the brand files of an app from one `brand.yaml` and a few master SVGs: colour tokens for light and
dark, SVG variants, favicon, PNG/ICO icons, a contrast report, and a one-file preview page.

Status: v0 (private). Python 3.14, [uv](https://docs.astral.sh/uv/), Typer.

## Install

```bash
uv tool install git+ssh://git@github.com/evocaslab/brandkit.git   # or: uv sync in a clone, then `uv run brandkit`
```

PNG and ICO files need [resvg](https://github.com/linebender/resvg) on `PATH` (or `BRANDKIT_RESVG=/path/to/resvg`).
Without it `build` still writes everything else and says so.

## Commands

| Command | What it does |
| --- | --- |
| `brandkit init <dir>` | Creates `<dir>/brand/` with a sample `brand.yaml` and six master SVGs. |
| `brandkit check <dir> [--json] [--strict]` | Validates the kit. Exit 0 ok, 1 findings, 2 no kit or bad usage. |
| `brandkit build <dir> [--check]` | Writes `brand/generated/`. A second run changes nothing; `--check` lists stale files. |
| `brandkit preview <dir>` | Writes `brand/generated/brandkit.html`, one self-contained page with no network use. |
| `brandkit resolve <form> <size> <theme> [--reduced-motion] [--dir D] [--json]` | Prints the file to show. |

`check` covers: strict schema, WCAG 2.2 AA/AAA contrast of the declared pairs in light and dark, every asset exists,
SVG size budget, no external URLs, scripts or `foreignObject`, colours that are not roles, maskable and circle-safe
geometry (a warning when a transform or text makes it unverifiable), a `prefers-reduced-motion` block in animated SVGs,
and stale generated files.

`build` writes: `tokens.css` (`:root`, `prefers-color-scheme`, `[data-theme]`), `tokens.json` (DTCG), `*-dark.svg`,
`*-mono.svg` (`currentColor`), `favicon.svg` (adapts to the colour scheme), `manifest.json`, and with resvg the PNG sizes
(favicon 16/32/48, apple-touch 180, icon 192/512, maskable 512, avatar 400/1024) and `favicon.ico`.

`preview` shows every asset on light and dark, circle and rounded crops at 16/32/64 px, colour roles and contrast ratios,
typography, the brand texts, the animation with a replay button, and the resolver's picks. Language (from `brand.yaml`)
and theme (Light, Dark, System) are accessible segmented controls (arrow keys, 44 px targets), remembered in
`localStorage`, and settable by URL hash such as `#dark,en`.

## Example

```console
$ brandkit init .
$ brandkit check .
WARNING not-built [generated]: nothing is built yet; run `brandkit build`
0 error(s), 1 warning(s)
$ brandkit build .
$ brandkit resolve animated 64 dark --reduced-motion
generated/still-dark.svg
```

## Resolver

`resolve` is a pure function (`brandkit.assets.resolve`). Forms fall back as animated, still, mark; avatar (circle-safe),
mark; favicon, small-mark, mark; maskable has no fallback. At 24 px or less a mark prefers the small mark. Under reduced
motion animated files are skipped. Test vectors for other implementations: `tests/data/resolve-vectors.json`.

## Development

`just q-check` runs format check, ruff, basedpyright and pytest with coverage. See [AGENTS.md](AGENTS.md).
