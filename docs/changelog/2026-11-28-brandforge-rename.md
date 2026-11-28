# claude/brandforge-env-rename: repo, package and env var follow the brandforge name

Requests: R-2611281331-743f, R-2611281305-f87b.

- The repo is `evocaslab/brandforge` (renamed from `evocaslab/brandkit`; the old history lives in the private archive
  `evocaslab/brandkit-history`). The PyPI package is `evocaslab-brandforge`; command and import stay `brandforge`.
- `BRANDFORGE_RESVG` replaces `BRANDKIT_RESVG`; the old name is read for one release with a deprecation warning.
  The test-only `BRANDKIT_CHROME` became `BRANDFORGE_CHROME` (old name still read).
- The skill moved to `skills/brandforge/SKILL.md` (name `brandforge`, repo `evocaslab/brandforge`).
- Committed worktree gitlinks (`.claude/worktrees/*`, `.worktrees/*`) dropped from the index and ignored.
- `B-261124-public-emails` closed: the history was rewritten and `repos-public-ready` prints `ok emails`.
