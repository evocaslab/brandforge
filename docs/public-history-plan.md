# Public history plan: fresh single-commit repo (dry run)

Request R-2611240152-8d82, R-2611251011-4303. Standard: HQ `practices/public-repo-standard.md` rule 2 (no personal
mailbox in public history; do not rewrite this repo's history). Status: a plan, nothing is created. The choice between
the two routes below, creating the public repo and the visibility switch are the maintainer's.

## Finding

`git log --all --format=%ae` on 2026-11-25 (50 commits):

| Count | Author identity | Domain | Status |
| --- | --- | --- | --- |
| 32 | `claude <…@gmail.com>` | personal mailbox | outside the safe list: this is the `emails` failure |
| 10 | `Alirex` and `claude <alirex+git@evocaslab.com>` | `evocaslab.com` | the organisation's own domain |
| 8 | `land-batch <land-batch@hq.local>` | `hq.local` | on the safe list |

The mailbox appears in the commit metadata only; no tracked file contains it (checked with a content search).

## Route A (recommended): fresh public repo, this one stays private

1. Create the public repo from a single initial commit of the tree described below, authored with a
   `<id>+<user>@users.noreply.github.com` address.
2. Set `git config user.email <id>+<user>@users.noreply.github.com` in the new clone, so every later commit is clean.
3. Keep this repo private (or archive it after proof). Work continues in the public repo; HQ's registry entry points to
   it.

Cost: the 50 commits of history stay private; the changelog in `docs/changelog/` keeps the story.

## Route B: rewrite this repo's history

`git filter-repo --mailmap` over all 50 commits, then force-push. Rejected by the standard (a force-push rewrites
history that open branches and worktrees depend on; the old objects stay in forks and caches). Listed so the choice is
explicit.

## Dry run of Route A: the tree that would be copied (90 tracked files)

Copied as they are:

| Path | Files | Note |
| --- | --- | --- |
| `src/evocaslab_brandkit/` | 37 | the package, templates, generated `brand.schema.json` |
| `tests/` | 18 | synthetic fixtures only ("Example Co") |
| `docs/changelog/`, `docs/design/`, `docs/README.md` | 11 | changelog entries and the name decision |
| `scripts/needs.py`, `needs.yaml`, `just/`, `justfile`, `pyproject.toml`, `uv.lock`, `Dockerfile`, `.dockerignore`, `.gitignore`, `.python-version` | 11 | tooling |
| `README.md`, `AGENTS.md`, `CLAUDE.md` | 3 | |

Left behind (or to review before the first commit):

| Path | Why |
| --- | --- |
| `docs/backlog/` (8 files) | internal planning items; the public repo starts its own backlog |
| `.claude/settings.json` | agent settings of this checkout; recreate in the public repo only if wanted |
| `examples/mentalang-development.yaml` | its header names another brand kit that lives in HQ and has Ukrainian and Russian sample texts; decide whether Mentalang is a public name before copying, else replace with an "Example Co" sample |
| `docs/changelog/2026-11-24-feat-rename-brandkit.md` | cites internal question ids (`hq#178`); reword before copying |

Scrub checks to run on the new tree before the first push: `just q-bulwark` (see `docs/security.md`), a search for
`/home/`, tailnet names and the personal mailbox, and `just repos-public-ready` for the new repo, which must print
`ok      emails`.

## Maintainer steps

1. Choose Route A or B. (A manual-action issue carries the commands.)
2. Create the public repo and run the copy, then the scrub checks above.
