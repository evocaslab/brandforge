# feat/exporters-interface: `exports:` in brand.yaml and one module per export format

Request R-2611232048-3ae5, item B-261129-exporters-interface (slice 1 of HQ `B-261123-brandkit-voice-and-exports`).

- `src/brandforge/exporters/`: an `Exporter` per format (name, spec, spec version, URL, note, declared outputs under
  `generated/`, `always_on`, a pure `render(brand) -> {path: text}`) in one `REGISTRY`. `dtcg` wraps the existing
  `tokens.json` and is always on; `tokens.py` and its output are unchanged.
- `exports:` (schema 1 top level, schema 2 `outputs.exports`): opt-in format names, default none. Unknown or duplicate
  names are config errors listing the known names; both JSON Schemas hold the names as an enum. `migrate` carries it.
- `build` refuses an exporter path outside `generated/`, an undeclared path, or a path another output writes.
- `brandforge formats [--json]` lists the registry; `agent-help` and the skill name it.
- A contract test runs over every registry entry (deterministic, paths, declared outputs) and requires a validator per
  format in `tests/exporter_validators.py`; `dtcg` reuses `tests/dtcg.py`.
- The sample kit and the golden corpus build the same bytes.
