# Architecture

brandforge is a command line tool. It reads one `brand.yaml` and a few master SVGs (a "kit"), checks them, and writes
derived files and a one-file brand book. It is one static Rust binary: no server, no database and no network use at run
time.

## Context

```mermaid
flowchart LR
    maintainer([Maintainer or CI])
    kit[(Kit in the app repo:<br/>brand/brand.yaml + masters + fonts)]
    registry[(HQ registry YAML<br/>work.yaml, personal.yaml)]
    bf[brandforge CLI]
    out[(brand/generated/:<br/>tokens, SVG variants, favicon,<br/>PNG/ICO, brand-book.html)]
    app[App build or website]

    maintainer -->|runs commands| bf
    kit -->|read| bf
    registry -->|read-only, report| bf
    bf -->|write| out
    out --> app
    out -->|reviewed in a browser| maintainer
```

- The kit is the only input that matters; `generated/` is always rebuilt from it.
- PNG and ICO rendering is compiled in (the `resvg` crate), so there is no external tool to install.
- `report` reads an HQ registry and each listed repo's kit, and never writes.

## Modules (`crates/brandforge/src/`)

The parts, by layer. An arrow means "uses"; only the main ones are drawn.

```mermaid
flowchart TD
    cli[main.rs, cli.rs<br/>clap commands, exit codes]
    subgraph commands
      start[scaffold, bootstrap, migrate<br/>init, init --from, schema 1 to 2]
      check[check<br/>validate]
      build[build, extension, banner, lockup<br/>plan + write]
      book[book_cmd, preview, devtab, folio,<br/>frames_cmd, sheet<br/>brand book, frame sheets]
      report[report<br/>registry report]
      dev[dev_cmd, devedit<br/>development block editor]
    end
    subgraph domain
      load[load, grouped, inherit, rules<br/>YAML, extends, schema, rules]
      model[model<br/>the typed brand.yaml]
      assets[assets<br/>asset list, resolver]
      colour[colour, terminal<br/>WCAG ratios, colour vision, terminal palette]
      svg[svgtools, animation, timeline, still, scope<br/>SVG and CSS transforms]
      tokens[tokens, fonts, glyphs<br/>DTCG tokens, font-face, glyph outlines]
      exporters[formats, exporters/<br/>one module per export format]
      text[booktext, preview_text, text, pyyaml<br/>safe Markdown, UI strings, output formatting]
      raster[raster<br/>PNG and ICO]
      legal[legal<br/>licence and trademark notice]
    end

    cli --> start & check & build & book & report & dev
    cli -->|formats| exporters
    check --> build
    book --> build
    report --> check & build
    start & check & book & report & dev --> load
    load --> model
    build --> exporters & assets & svg & raster & legal
    exporters --> tokens
    check --> colour & svg & text
    book --> colour & svg & tokens & text
```

Layers: `cli.rs` parses arguments and maps results to exit codes (0 ok, 1 findings, 2 no kit or bad usage); the command
modules do one job each; the domain modules work on the parsed `Brand` model.

## Key decisions

- **Parse, don't validate.** `load` checks `brand.yaml` against a JSON Schema built into the binary (one per file shape,
  see [the JSON Schemas](CONTRIBUTING.md#the-json-schemas)), turns a `schema: 2` file into the `schema: 1` shape
  (`grouped`), then parses it once into the strict types of `model` and applies the rules a schema cannot say (`rules`).
  Later code takes the model.
- **Plan, then write.** `build::plan` computes every output in memory; `build::build` saves a file only when its bytes
  change. There are no timestamps, so a second run changes nothing, and `build --check` lists stale files. A test pins
  this idempotency.
- **`check` is pure.** It reads files and never writes. It compares `generated/` with a fresh plan to find stale files.
- **The book loads nothing from the network.** Fonts, images and the replay script are inline; a test pins it. User text
  goes through a small Markdown subset (`booktext`) that refuses external URLs and scripts.
- **Safe SVG only.** `svgtools` rejects external URLs, scripts and `foreignObject`, and every animation sits inside
  `prefers-reduced-motion: no-preference`.
- **The Python reference is the recorded spec.** The crate was ported from a Python package that has since been removed.
  Its outputs and messages are kept as the golden corpus (`tests/golden/`) and the parity vectors (`tests/data/`), and
  the `parity_*` tests compare the binary with them.
- **Family kits merge before parsing.** `extends:` names a family brand file in the repo. `inherit::resolve` follows
  the chain with an injected file reader, rebases the family's file paths onto the kit, and merges (maps by key, lists
  and scalars replace, `null` unsets). The merged document then goes through the JSON Schema and the model like any kit;
  the model keeps the family directories, so inherited files may live there and only there.

```mermaid
flowchart LR
    core[(core/brand.yaml)]
    family[(family/brand.yaml<br/>extends: ../core/brand.yaml)]
    kit[(lib/brand.yaml<br/>extends: ../family/brand.yaml)]
    rebase[rebase paths<br/>onto the kit]
    merge[merge<br/>maps by key, replace, null unsets]
    model[schema + model checks<br/>plus family dirs]
    out[(lib/generated/)]
    core --> rebase
    family --> rebase
    rebase --> merge
    kit --> merge
    merge --> model --> out
```

- **One module per export format.** `formats::REGISTRY` lists every format (name, spec and version, declared outputs,
  `always_on`, a pure `render(&Brand)` from `exporters/`). `build::plan` renders the always-on ones (`dtcg`:
  `tokens.json`) plus those `exports:` names. The accepted names are `model::EXPORT_NAMES`, which the JSON Schemas hold
  as an enum.

```mermaid
flowchart LR
    yaml[(brand.yaml<br/>exports: or outputs.exports)]
    names[model::EXPORT_NAMES<br/>checked by schema and model]
    registry[formats::REGISTRY<br/>dtcg always on, others opt-in]
    render[exporters::render_selected<br/>path -> text under generated/]
    plan[build::plan<br/>+ manifest]
    formats[brandforge formats<br/>text or --json]
    yaml --> names --> render
    registry --> render --> plan
    registry --> formats
```

- **The resolver is a pure function** (`assets`) with test vectors in `tests/data/resolve-vectors.json`, so other
  implementations can copy it.

## Data flow of `build`

```mermaid
sequenceDiagram
    participant U as User
    participant C as cli
    participant L as load
    participant B as build
    participant F as generated/
    U->>C: brandforge build DIR
    C->>L: load brand.yaml (schema, then model)
    L-->>C: Brand
    C->>B: build(kit, Brand)
    B->>B: plan: tokens, SVGs, manifest, raster jobs
    B->>F: write only changed files (PNG and ICO rendered here)
    B-->>C: report
    C-->>U: summary, exit code
```

## Files

| Path | Role |
| --- | --- |
| `crates/brandforge/` | The crate (above). `assets/` holds the schemas, the sample kit and the book's CSS and JS; `tests/` the parity and acceptance tests. |
| `tests/` | Golden corpus, parity vectors and third-party fixtures. |
| `examples/` | Sample `development:` block. |
| `Dockerfile` | Image with the Rust binary (locked dependencies, resvg compiled in, non-root). |
| `just/` | `q-check`, the gate, and the Docker recipes. |

See [user stories](docs/user-stories.md) for who uses which command, and [usage](docs/usage.md) and
[configuration](docs/configuration.md) for every option.
