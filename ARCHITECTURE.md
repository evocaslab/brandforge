# Architecture

brandforge is a command line tool. It reads one `brand.yaml` and a few master SVGs (a "kit"), checks them, and writes
derived files and a one-file brand book. It has no server, no database and no network use at run time.

## Context

```mermaid
flowchart LR
    maintainer([Maintainer or CI])
    kit[(Kit in the app repo:<br/>brand/brand.yaml + masters + fonts)]
    registry[(HQ registry YAML<br/>work.yaml, personal.yaml)]
    resvg[[resvg<br/>optional, external]]
    bf[brandforge CLI]
    out[(brand/generated/:<br/>tokens, SVG variants, favicon,<br/>PNG/ICO, brand-book.html)]
    app[App build or website]

    maintainer -->|runs commands| bf
    kit -->|read| bf
    registry -->|read-only, report| bf
    bf -->|rasterise| resvg
    bf -->|write| out
    out --> app
    out -->|reviewed in a browser| maintainer
```

- The kit is the only input that matters; `generated/` is always rebuilt from it.
- `resvg` is the one external tool. Without it `build` writes everything except PNG and ICO files and says so.
- `report` reads an HQ registry and each listed repo's kit, and never writes.

## Containers (modules)

Historical note: the diagram below was drawn for the Python package (removed 2026-12-17); the Rust modules in
`crates/brandforge/src/` keep the same names and layers (`cli.py` is `cli.rs`, `check.py` is `check.rs`, and so on).
Redrawing it for the crate is a follow-up. The parts, by layer:

```mermaid
flowchart TD
    cli[cli.py<br/>Typer commands]
    subgraph commands
      scaffold[scaffold.py, bootstrap.py<br/>init, init --from]
      check[check.py<br/>validate]
      build[build.py, extension.py, banner.py<br/>plan + write, extension icons, README banner]
      preview[preview.py, devtab.py, sheet.py<br/>brand book, frame sheets]
      report[report.py<br/>registry report]
      devedit[devedit.py<br/>dev block editor]
    end
    subgraph domain
      config[config.py, schema.py, profiles.py<br/>strict model of brand.yaml, must-haves per profile]
      inherit[inherit.py<br/>extends: merge, rebase, chain]
      assets[assets.py<br/>asset list, resolver]
      contrast[contrast.py, cvd.py, terminal.py<br/>WCAG ratios, colour-vision check, terminal palette]
      svg[svgtools.py, animation.py, timeline.py, still.py, scope.py<br/>SVG and CSS transforms]
      tokens[tokens.py, fonts.py<br/>DTCG tokens, @font-face]
      exporters[exporters/<br/>one module per export format, REGISTRY]
      text[booktext.py, preview_text.py<br/>safe Markdown, UI strings]
    end

    cli --> scaffold & check & build & preview & report & devedit
    cli -->|formats| exporters
    build --> exporters
    exporters --> tokens
    check --> build
    preview --> build
    report --> check & build
    check & build & preview & devedit --> config
    config --> inherit
    build & preview --> assets
    build & check & preview --> contrast
    build & check & preview --> svg
    build & preview --> tokens
    preview & check --> text
```

Layers: `cli.py` parses arguments and maps results to exit codes (0 ok, 1 findings, 2 no kit or bad usage); the command
modules do one job each; the domain modules are pure functions of the parsed `Brand` model.

## Key decisions

- **Parse, don't validate.** `brand.yaml` is checked against a generated JSON Schema (`brand.schema.json`, made from the
  pydantic model by `schema_gen.py`), then parsed once into strict models in `config.py`. Later code takes the model.
- **Plan, then write.** `build.plan` computes every output as bytes; the writer saves a file only when its bytes
  change. There are no timestamps, so a second run changes nothing, and `build --check` lists stale files. A test pins
  this idempotency.
- **`check` is pure.** It reads files and never writes. It compares `generated/` with a fresh plan to find stale files.
- **The book loads nothing from the network.** Fonts, images and the replay script are inline; a test pins it. User text
  goes through a small Markdown subset (`booktext.py`) that refuses external URLs and scripts.
- **Safe SVG only.** `svgtools.py` rejects external URLs, scripts and `foreignObject`, and every animation sits inside
  `prefers-reduced-motion: no-preference`.
- **Family kits merge before parsing.** `extends:` names a family brand file in the repo. `inherit.resolve` follows
  the chain with an injected file reader, rebases the family's file paths onto the kit, and merges (`inherit.merge`:
  maps by key, lists and scalars replace, `null` unsets). The merged document then goes through the JSON Schema and the
  model like any kit; the family directories travel as validation context, so inherited files may live there and only
  there.

```mermaid
flowchart LR
    core[(core/brand.yaml)]
    family[(family/brand.yaml<br/>extends: ../core/brand.yaml)]
    kit[(lib/brand.yaml<br/>extends: ../family/brand.yaml)]
    rebase[rebase paths<br/>onto the kit]
    merge[merge<br/>maps by key, replace, null unsets]
    model[schema + model checks<br/>context: family dirs]
    out[(lib/generated/)]
    core --> rebase
    family --> rebase
    rebase --> merge
    kit --> merge
    merge --> model --> out
```

- **One module per export format.** `exporters/` holds a registry of `Exporter` entries (name, spec and version,
  declared outputs, `always_on`, a pure `render(brand) -> {path: text}`). `build.plan` renders the always-on ones
  (`dtcg`: `tokens.json`) plus those `exports:` names, and refuses a path outside `generated/`, an undeclared path, or a
  path another output writes. `config.EXPORT_NAMES` is filled from the registry when the package is imported (as
  `NORMALISERS` is by `config2`), so the model checks names without importing the exporters; `schema_gen` writes the
  names as the `exports` enum. A contract test runs over every entry and needs a validator per format.

```mermaid
flowchart LR
    yaml[(brand.yaml<br/>exports: or outputs.exports)]
    model[config.Brand.exports<br/>checked against EXPORT_NAMES]
    registry[exporters.REGISTRY<br/>dtcg always on, others opt-in]
    pick[selected: always-on + listed]
    render[render each: path -> text<br/>under generated/, declared, no clash]
    plan[build.plan texts<br/>+ manifest]
    formats[brandforge formats<br/>text or --json]
    yaml --> model --> pick
    registry --> pick --> render --> plan
    registry --> formats
```

- **The resolver is a pure function** (`assets.resolve`) with test vectors in `tests/data/resolve-vectors.json`, so
  other implementations can copy it.

## Data flow of `build`

```mermaid
sequenceDiagram
    participant U as User
    participant C as cli.py
    participant K as config.py
    participant B as build.py
    participant R as resvg
    participant F as generated/
    U->>C: brandforge build DIR
    C->>K: load brand.yaml (schema, then model)
    K-->>C: Brand
    C->>B: plan(Brand, masters)
    B-->>C: files as bytes (tokens, SVGs, manifest)
    C->>R: rasterise sizes (if resvg is found)
    C->>F: write only changed files
    C-->>U: summary, exit code
```

## Files

| Path | Role |
| --- | --- |
| `crates/brandforge/` | The crate (above). `assets/` holds the schemas, the sample kit and the book's CSS and JS. |
| `tests/` | Unit, golden and integration tests; `resvg` tests skip when it is absent. |
| `examples/` | Sample `development:` block. |
| `Dockerfile` | Image with the Rust binary (locked dependencies, resvg compiled in, non-root). |
| `just/` | `q-check`, the gate, and the Docker recipes. |

See [user stories](docs/user-stories.md) for who uses which command, and the [README](README.md) for every option.
