# feat/cvd-check: colour-vision-deficiency check

Request: R-2611220000-38f5.

- `brandkit check` simulates protanopia, deuteranopia and tritanopia (Machado et al. 2009, severity 1.0, linear RGB,
  pure Python) and warns `cvd-indistinct` for role pairs closer than a CIEDE2000 minimum, per simulation and theme.
- Optional `cvd:` block in brand.yaml: `groups` of roles and `min_delta_e` (default 10). Default group: success,
  warning, danger, info (when present) plus primary.
- `brandkit preview`: a "Colour-vision check" section with normal and simulated swatches and distances, labelled
  with text, for light and dark.
