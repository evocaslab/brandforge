# Rust port: exporters, terminal palette and legal

- The Rust library writes `_brand.yml`, the Vale style, `DESIGN.md`, `terminal.json` and the REUSE snippet byte for
  byte as the Python tool does; `tests/data/parity/export.json` pins it. No command writes them yet (that comes with
  `build`).
- `pyyaml::safe_dump` writes YAML as PyYAML's `safe_dump` does (quoting, folding at 1000 columns, key order);
  `tests/data/parity/yaml.json` pins it.
- The Rust `check` now ignores case in banned words the way Python does (`casefold`).
- Not ported: outlined lockups (`generated/<id>.svg`), so `_brand.yml` from the Rust library names the lockup master
  where the Python build of a kit with `<text>` in it names the generated file.
