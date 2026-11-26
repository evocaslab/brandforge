# Public name and implementation language

Decided 2026-11-23 (R-2611232108-f6dc, R-2611232111-8ff0, R-2611232112-942f, R-2611232144-5785). Backlog item
`B-261123-brandkit-name-and-rust-port` (HQ).

## Words

Three terms stay apart, and none of them carries the tool's name:

| Term | Meaning | Today |
| --- | --- | --- |
| Brand kit | the source folder `brand/` (`brand.yaml`, masters) | same |
| Brand book | the generated human page | `generated/brandkit.html`, command `preview` |
| Generated files | tokens, favicons, PNG, ICO | `generated/` |

The book file and command carry the tool's name today, so a rename would leave them stale. In the rename change: file
`brand-book.html`, command `<tool> book`, `preview` stays an alias.

## Name

`brandkit` is a generic noun: weak for search and for a trademark. `livery` (the working name in HQ's
`docs/design/tool-brands/livery/BRAND.md`) is taken on crates.io, PyPI and npm, so it cannot be a registry name.

Registry lookups on 2026-11-23 (plain HTTP name lookups, 404 = free):

| Name | crates.io | PyPI | npm | GitHub org, domain, trademark |
| --- | --- | --- | --- | --- |
| `livery` | taken | placeholder | taken | unknown |
| `brandkit` | free | free | free | unknown |
| `brandforge` | free | free | free | unknown |
| `kitmark` | free | free | free | unknown |
| `tintbook`, `palettekit`, `chromaset` | free | free | free | unknown |

Taken on at least one registry: swatch, hueforge, crest, signet, emblem, inkpot, stencil, swatchbook, colophon.

**Decision (default, pending the maintainer's answer to the open question):** `brandforge`; runner-up `kitmark`. It says
what the tool does, is short and is free on all three registries. `unknown` surfaces (GitHub org, domain, trademark
search) are checked before anything is reserved. Reserving a name publishes a placeholder, so it is a maintainer step
(a `manual-action`), not something an agent does.

Until the rename lands, the repo and CLI stay `brandkit`.

## Language

**Decision: port to Rust.** The maintainer's rule is "we try to move all to Rust" for public tools. The tool fits:

- It is file transforms and checks: YAML in, SVG, CSS, JSON and HTML out, plus PNG and ICO through resvg, which is a
  Rust crate (`resvg`), so the pinned binary and the Docker image go away.
- One static binary replaces uv, Python 3.14 and the resvg download.
- The acceptance suite already exists and is language-neutral: the idempotency test (two builds, no diff), the golden
  outputs of the sample kit, the JSON Schema for `brand.yaml` and the DTCG validator.

Port plan (each step its own item, Python stays the reference until the last one):

1. A Rust workspace in the repo with the `brand.yaml` model and loader, validated against the same JSON Schema.
2. `check`: every finding code of the Python tool, compared on the sample kit and on the test fixtures.
3. `build`: tokens (CSS, DTCG JSON), SVG variants, manifest, favicons and the raster export through the `resvg` crate;
   byte-identical output to the Python build on the sample kit.
4. `preview` / `book`: the book page, no network, the offline test kept.
5. Cut over: the Rust binary passes the whole suite, Python is removed, the Docker image is rebuilt from the binary.

Fonts need care: `check` reads the font's cmap (fontTools today); the Rust equivalent is a font-parsing crate, picked in
step 2 after a docs check.

## Update 2026-11-26

The maintainer chose `brandkit` under the `evocaslab-` prefix (R-2611262105-f46c): package `evocaslab-brandkit`, CLI
`brandkit`, so the repo name already matches and no GitHub rename is needed. The `brandforge` name above is history.

## Open

- Maintainer question: the final name (default `brandforge`). Answered 2026-11-26: `evocaslab-brandkit`, see above.
- Rename item and port items: filed in HQ with `repo: evocaslab/brandkit`.
