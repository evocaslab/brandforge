---
id: B-261129-terminal-palette
status: todo
requested: 2026-11-27
area: build
size: s
priority: 21
request: R-2611220008-8723
---

# Terminal palette `generated/terminal.json` (rollout S3)

Slice S3 of HQ's brand-kit rollout (HQ `docs/design/brand-rollout.md`, item `B-261127-brandkit-rollout-s1-s4`). CLI
tools of a brand need its colours in a terminal: truecolor where supported, else the nearest xterm-256 or ANSI-16.

## Plan

1. `build` writes `generated/terminal.json`: per role and theme, `truecolor` (`#RRGGBB` and the `38;2;r;g;b` SGR), the
   nearest xterm-256 index (CIEDE2000 or a documented simpler distance) and the nearest ANSI-16 name and index.
   Deterministic, written only when its bytes change.
2. `check` tests each text role (roles used as `fg` in `pairs` with kind `text`, or a documented role set) against a
   dark and a light terminal background (document the assumed hex values): an error when a role is under 4.5:1 on
   both backgrounds (it is unreadable everywhere); the report row shows both ratios.
3. `terminal.json` documents `NO_COLOR` (https://no-color.org): a field that says consumers must print no colour when
   it is set, and a small Python helper example in the README.

## Done when

- Two builds give no diff; the golden corpus is refreshed (`just q-golden-refresh`).
- `check` fails a role under 4.5:1 on both terminal backgrounds (test), and passes the sample kit.
- README lists the output and the `NO_COLOR` rule.
