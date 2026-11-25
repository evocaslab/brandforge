# Security scan record

`just q-bulwark` runs `bulwark scan static . --preset public` (rules, gitleaks history, zizmor, osv). It needs `bulwark`
on `PATH` and `BULWARK_RULES` set to the bulwark clone's `rules/` directory. Findings are fixed or recorded here, one by
one (R-2611240152-8d82, R-2611251011-4303).

## Last scan: 2026-11-25

One finding, accepted as a false positive.

| Rule | Where | Severity | Decision |
| --- | --- | --- | --- |
| `js-innerhtml` | `src/brandkit/templates/preview.js:99` (`wire`) | medium | Accepted. |

Why it is safe: the replay button restarts the preview animation. `original` is the `innerHTML` that the same `#anim`
element held when the page loaded (the generated, already-checked SVG), and the click handler writes that string back
after clearing the element. No user input, URL, hash or `localStorage` value reaches the sink. `brandkit check` already
rejects scripts, `foreignObject` and external URLs in SVG files, and a test pins that the page loads nothing from the
network. Revisit if the handler ever takes input from anywhere else.
