# feat/design-md-export: the `design-md` export (`generated/DESIGN.md` for coding agents)

Request R-2611231422-0368, item B-261129-design-md-export (slice 4 of HQ `B-261123-brandkit-voice-and-exports`).

- Exporter `design-md` (opt-in, Google Labs DESIGN.md spec `alpha`): YAML front matter with `version`, `name`,
  `description`, `colors` (mode-agnostic roles flat, the others in `light` and `dark` groups), `typography` (a token
  per font role and per numeric file weight), and `rounded`, `spacing`, `motion` from matching `tokens:` groups when
  present; then Overview, Colors, Typography, Layout, Shapes, Motion, Voice & Content Strategy and Do's and Don'ts
  sections, each left out when empty (the voice sections without a `voice:` block).
- A validator for the spec's shape (`tests/design_md.py`), a pinned sample output, and a test that runs the real
  `design.md lint` when the CLI is installed.
- The sample kit does not list `design-md` under `exports:`, so the golden corpus is unchanged.
