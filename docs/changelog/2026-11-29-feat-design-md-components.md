# feat/design-md-components: a `components` block in the DESIGN.md export

Request R-2611231422-0368, item B-261129-design-md-components.

- `generated/DESIGN.md` gets a `components` block: one component per `pairs:` entry and theme, named `<bg>-<fg>`
  (`<bg>-<fg>-dark` for the dark theme when a role differs by mode), with `backgroundColor` and `textColor` as token
  references (`{colors.<role>}` for a mode-agnostic role, `{colors.light.<role>}`/`{colors.dark.<role>}` otherwise).
  `design.md lint` now runs its contrast rule on every pair, and the sample kit gives no `orphaned-tokens` warning.
- A `## Components` section lists each pair with its kind, WCAG level and use; a kit without pairs has neither.
- The test validator checks that every component reference resolves to a defined token.
