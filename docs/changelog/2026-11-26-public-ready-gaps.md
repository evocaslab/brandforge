# claude/public-ready-gaps: dossier, agent integration, scan findings

Request: R-2611261911-e5b4.

- `dossier.yaml`, `CHANGELOG.md` and keyed user stories (`## US-n: <goal>` with a YAML block each), so
  `dossier check` passes its dossier, stories and contracts checks.
- `brandforge agent-help` and `schema_version` (1) in every `--json` output; the skill `skills/brandkit/SKILL.md`
  and the README section "Use with AI agents".
- The public bulwark scan is clean: pinned uv and just in the workflows, no cache in the release build, no piped
  installer in `needs.yaml` (record in `docs/security.md`).
