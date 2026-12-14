# feat-rename-brandforge: the tool is now `brandforge`

Requests: R-2611232108-f6dc, R-2611232144-5785. Decision: `docs/design/name-and-language.md` (maintainer question, answer
`brandforge`).

- Package, CLI, Docker image and docs: `brandkit` -> `brandforge` (`brandforge build`, `check`, `init`, `resolve`).
- The brand book command is `brandforge book`; `preview` stays as a hidden alias. The file is
  `generated/brand-book.html` (was `brandkit.html`); the old file is not deleted by `build`.
- The animation loader is `generated/brandforge-animate.js` and its attributes are `data-brandforge-anim` and
  `data-brandforge-replay`: pages that use the old names need updating (a rename, no alias).
- `check` reports generated files as stale until `brandforge build` runs once (the header line names the tool).
- Registry reservation (crates.io, PyPI, npm) and the GitHub repo rename are maintainer steps (manual-action).
