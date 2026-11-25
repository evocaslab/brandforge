# Fresh-history plan for the public repo (dry run)

Request R-2611240152-8d82, item `B-261124-public-emails`. Rule: [public-repo-standard](https://github.com/evocaslab/hq/blob/main/practices/public-repo-standard.md) rule 2:
do not rewrite this repo's history.

## Why

`git log --all` shows a personal mailbox as author or committer on 32 commits, plus `land-batch@hq.local`. The safe
list is `users.noreply.github.com`, `noreply.github.com`, `hq.local`. The `evocaslab.com` identity (23 commits) is the
project domain; keeping it is a maintainer decision.

## Proposal

1. Create the public repo from one fresh commit of the current tree (no history), with
   `git config user.email <id>+<user>@users.noreply.github.com` set before the commit.
2. Keep this repo private (or archive it) after the proof.
3. The maintainer creates the public repo and switches visibility (`manual-action`).

## Dry run: copied

All tracked files (173 at the time of writing, `git ls-files`) except the list below: `src/`, `tests/`, `brand/`,
`docs/` (design, changelog), `.github/workflows/`, `Dockerfile`, `just/`, `justfile`, `LICENSE`, `NOTICE`, `README.md`,
`AGENTS.md`, `CLAUDE.md`, `pyproject.toml`, `uv.lock`, `needs.yaml`, `scripts/needs.py`.

## Dry run: left behind (to confirm)

- `docs/backlog/` items that reference the private HQ (move them to HQ or drop them at copy time).
- `.claude/settings.json`: agent settings, not part of the product.
- `examples/mentalang-development.yaml`: AGENTS.md says fixtures are synthetic ("Example Co"); check that this file
  holds no real client's name, texts or colours before it is copied.
- Never copied: untracked `.claude/worktrees/`, `.worktrees/`, `.venv/`, caches.

## Decisions for the maintainer

1. Fresh repo (recommended) or a history rewrite.
2. Keep the `evocaslab.com` commit identity, or use the GitHub noreply address.
3. Fate of `examples/mentalang-development.yaml`.

Done when the maintainer has chosen; then `just repos-public-ready evocaslab/brandkit` (in HQ) prints `ok      emails`
on the repo that will be public.
