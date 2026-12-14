# Own brand kit passes `check --strict`; dev-flow model renamed

- `brand/brand.yaml` gains a `legal:` block (all rights reserved, text in `brand/legal/`) and an identity `colour_map`
  for the dark values the SVG masters already carry in their own style block; `brand/generated/` is built and committed.
  `brandforge check brand --strict` reports 0 warnings.
- The dev-flow Atlas model names brandforge instead of brandkit (workspace, title, repo, element id and file).
  `atlas` is not installed on this machine, so `atlas check` was not run here.

Closes: B-261213-own-kit-strict-and-atlas-name
