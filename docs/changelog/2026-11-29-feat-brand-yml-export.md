# feat/brand-yml-export: exporter `brand-yml` writes `generated/_brand.yml` for Quarto and Shiny

Request R-2611231422-0368, item B-261129-brand-yml-export (slice 3 of HQ `B-261123-brandkit-voice-and-exports`).

- `src/brandforge/exporters/brand_yml.py`, opt-in (`exports: [brand-yml]`): `meta.name`; `logo.images` plus
  `small`/`medium`/`large` (small mark, mark, lockup through the asset resolver, still files only, `{light, dark}` when
  a dark file exists); `color.palette` (every role's light value) and the theme colours naming palette entries;
  `typography.fonts` (`source: file`, self-hosted files with weight and style) and `base`/`headings`/`monospace`
  families. Paths are relative to `generated/`; keys the kit cannot fill are left out. Byte-stable YAML with a header.
- The validator checks the output against brand.yml's published JSON Schema, vendored with its Quarto-format source in
  `tests/fixtures/brand-yml/` (posit-dev/brand-yml `ffd9b0a`, schema of Quarto 1.6.37, MIT): once as published and
  once with Quarto's `object` keyword turned into standard JSON Schema (`closed` and `required` from the YAML source),
  plus logo-name and palette-name references.
- The sample kit does not list the format, so the golden corpus is unchanged; a test pins the sample's output.
- `brandforge formats` lists it; both JSON Schemas carry the name in the `exports` enum.
