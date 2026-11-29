---
id: B-261129-design-md-components
status: todo
requested: 2026-11-29
area: build
size: s
priority: 3
request: R-2611231422-0368
---

# DESIGN.md export: a `components` block from `pairs:`

`generated/DESIGN.md` has colours and typography but no `components`, so the DESIGN.md linter warns
`orphaned-tokens` and its contrast check has nothing to test. brand.yaml's `pairs:` (foreground on background role
pairs) map naturally to components (`button-primary: {backgroundColor: "{colors.primary}", textColor:
"{colors.on-primary}"}`).

## Done when

The sample kit's DESIGN.md has one component per pair, the linter gives no `orphaned-tokens` warning, and the pinned
sample output is refreshed.
