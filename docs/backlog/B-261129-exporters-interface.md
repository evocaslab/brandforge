---
id: B-261129-exporters-interface
status: todo
requested: 2026-11-23
area: build
size: s
priority: 13
request: R-2611232048-3ae5
---

# `exports:` in brand.yaml and one module per export format

Slice 1 of HQ `B-261123-brandkit-voice-and-exports` (research: HQ `docs/research/2026-11-23-brand-as-code.md`). The
maintainer rule (R-2611232048-3ae5): brandforge must export to DTCG and to the other formats tools read.

## Plan

1. `exports:` (optional list, both schemas) names extra output formats; unknown names are a config error. Default:
   none, so existing kits and the golden corpus do not change. `tokens.json` (DTCG) stays always on.
2. An exporter registry: one module per format under `src/brandforge/exporters/`, each with a name, the spec version
   it targets, a one-line note, its output path(s) under `generated/`, and a pure `render(brand) -> dict[path, text]`.
3. `brandforge formats` (text and `--json`) lists every exporter with its spec version and note, DTCG included.
4. A contract test every exporter must pass: deterministic (two builds, no diff), only writes under `generated/`, and a
   validator hook per exporter.

## Done when

`exports: []` and no key build the same bytes as today; `brandforge formats` lists DTCG; README documents `exports:`.
