# brandforge: rules for agents

Read [README.md](README.md) first. Binding rules:

- Edit files with Edit/Write, not `cat >`, `sed -i` or Python heredocs through Bash. For many edits, write a script in
  the session scratchpad and run it.
- Fixtures, docs and the sample kit are synthetic ("Example Co"). Never copy a real client's name, texts or colours into
  this repo.
- Generated output is deterministic: write a file only when its bytes change, no timestamps. Keep the idempotency test
  green.
- The preview page loads nothing from the network; a test pins it.
- Cite the request id (`R-...`) in commits. Work on a branch; the maintainer lands.

## Recipes

Gate: `just q-check`. Prefix table (one prefix per concern, see the HQ practices on justfile layout):

| Prefix | Meaning |
| --- | --- |
| `q-` | quality: `q-rust`, `q-reuse` (a licence for every file), `q-check` (the gate: both), `q-secrets` (whole-history secret scan) |
| `release` | `release <version> [push]`: checks and a recorded gate pass, then an annotated tag `v<version>` (local unless `push`) |

The root `justfile` imports `just/*.just`.

## Dev flow

Repo kind: **library** (a Rust CLI, consumed as release binaries by tag; no deployed environment). Flow:
the maintainer's `practices/dev-flow.md`, tiers in `practices/gate-tiers.md`; the model is
`docs/architecture/dev-flow` (Atlas; `atlas check docs/architecture/dev-flow --repo-root .`).

| Tier | Where | What runs |
| --- | --- | --- |
| T0 commit | the prek commit hooks (`.pre-commit-config.yaml`; once per clone: `prek install`) | file basics, gitleaks, justfile format, zizmor, cargo fmt, needs lint, `reuse`, `dossier`, `dev-flow` (`tierline check`) |
| T1 push | `just q-check` | the whole gate (`q-rust`, `q-reuse`) before hand-back |
| T2 landing | `check.yml` on a pull request | jobs `gate` (fmt, clippy, `dev-flow`, `reuse`, `dossier`) and `rust` (tests); light, so nothing is skipped |
| T3 main | `check.yml` on push to main | the same jobs; `pages.yml` publishes the docs site |
| T4 nightly | `nightly.yml` on `main`, daily | `just q-check`, the commit hooks on all files, `just q-secrets`; a red run blocks the next tag |

- Environments: none deployed except the docs site (`pages.yml`). Promotion is by tag `vX.Y.Z`; `release.yml`
  builds the Rust binaries for linux and macOS, writes checksums and provenance and attaches them to a GitHub Release.
  Cut a tag only from a green main, with `just release <version>` (`push` publishes it).
- Changelog: every user-visible change adds its entry under `## [Unreleased]` in `CHANGELOG.md` in the same commit
  (one note per landed branch also goes in `docs/changelog/`); internal-only changes are not listed.
- A refusal at commit or landing is fixed at its cause on the branch, then run again. Never `--no-verify` or `SKIP=`,
  never a hand-written push to main; a weakened gate needs a `Gate-change:` line.
- WIP is committed and pushed to the work branch too. An unlanded or WIP branch merges `origin/main` first, then
  continues, and lands only by the dev flow.
- To find HQ practices or backlog items, call the `hq` MCP tools first (`practices_for`, `practices_get`, `practices_search`, `backlog_list`, `backlog_get`; load them with ToolSearch `hq`); fall back to the HQ checkout's files (`~/dev/hq/practices/`) and `just` when the server is not connected. Reasoning: the HQ practice `agent-instructions` (section "Use the MCP for practices and tasks").
- Conformance: dev-flow, mcp-practices-rule

## Tasks live in HQ

This repo keeps no `docs/backlog/B-*.md` files: its tasks live in HQ's backlog (`backlog_repo.source = hub`,
exported at `318121013d9b5de3bb8f9132ecf7c70f520dabae`). Pick, claim, note, file and close them with the `hq` MCP (`backlog_next`,
`backlog_file`, `backlog_done`) or `hq backlog`; the `no-backlog-files` hook refuses an item file. The old
text of an item: `git show 318121013d9b5de3bb8f9132ecf7c70f520dabae:docs/backlog/<id>.md`. Practice:
`tasks-in-hq`.
