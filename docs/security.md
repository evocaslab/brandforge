# Security scan record

`just q-bulwark` runs `bulwark scan static . --preset public` (rules, gitleaks history, zizmor, osv). It needs `bulwark`
on `PATH` and `BULWARK_RULES` set to the bulwark clone's `rules/` directory. Findings are fixed or recorded here, one by
one (R-2611240152-8d82, R-2611251011-4303).

## Last scan: 2026-11-25

One finding on the tree after merging `main` (the `js-innerhtml` hit in the preview script, seen on the earlier
`feat/v0` tree, is gone with the new code), accepted.

| Rule | Where | Severity | Decision |
| --- | --- | --- | --- |
| `agent-pipe-to-shell` | `needs.yaml:20` (`fix:` of the `uv` tool) | medium | Accepted. |

Why it is safe: the line is the documented install hint for `uv` (the vendor's own installer URL), printed by
`scripts/needs.py` when `uv` is missing. Nothing runs it: no workflow, hook or recipe executes a `fix:` value. The file
is generated from HQ's `needs.yaml` template, so a change belongs there. Revisit if a `fix:` value is ever executed
automatically.
