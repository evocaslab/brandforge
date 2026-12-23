# Public name and implementation language

Decided 2026-11-23 (R-2611232108-f6dc, R-2611232111-8ff0, R-2611232112-942f, R-2611232144-5785). Backlog item
`B-261123-brandkit-name-and-rust-port` (HQ).

## Words

Three terms stay apart, and none of them carries the tool's name:

| Term | Meaning | Today |
| --- | --- | --- |
| Brand kit | the source folder `brand/` (`brand.yaml`, masters) | same |
| Brand book | the generated human page | `generated/brand-book.html`, command `book` (`preview` is an alias) |
| Generated files | tokens, favicons, PNG, ICO | `generated/` |

## Name

**Decision:** `brandforge` (confirmed by the maintainer on 2026-11-23 and applied; checked again on 2026-11-28). The
repository and command are `brandforge`; the package name is `evocaslab-brandforge`.

`brandkit`, the earlier name, is a generic noun: weak for search and for a trademark. `livery` (an earlier working name)
is taken on crates.io, PyPI and npm, so it cannot be a registry name.

Registry lookups on 2026-11-23 (plain HTTP name lookups, 404 = free):

| Name | crates.io | PyPI | npm | GitHub org, domain, trademark |
| --- | --- | --- | --- | --- |
| `livery` | taken | placeholder | taken | unknown |
| `brandkit` | free | free | free | unknown |
| `brandforge` | free | free | free | checked later, below |
| `kitmark` | free | free | free | unknown |
| `tintbook`, `palettekit`, `chromaset` | free | free | free | unknown |

Taken on at least one registry: swatch, hueforge, crest, signet, emblem, inkpot, stencil, swatchbook, colophon.

The other surfaces of `brandforge`:

- The bare GitHub account `brandforge` is taken; `brandforge.com`, `.dev` and `.app` are registered; `brandforge.io`
  had no registration record on 2026-12-22.
- A web search (no trademark database) found an unrelated AI brand builder called BrandForge. So write the prefixed
  package name in titles and describe the tool as a CLI that builds and checks brand kits, never as an "AI brand
  builder". No professional trademark search was made.
- Reserving a name publishes to a registry, so it is a maintainer step. The package is not published yet.

## Language

**Decision: Rust** (done: the tool is a Rust crate and the Python code is removed). The maintainer's rule is "we try to
move all to Rust" for public tools, and the tool fits:

- It is file transforms and checks: YAML in, SVG, CSS, JSON and HTML out, plus PNG and ICO through `resvg`, which is a
  Rust crate.
- One static binary replaces an interpreter and a separate renderer download.
