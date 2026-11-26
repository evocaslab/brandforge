# Changelog

All notable changes. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions:
[SemVer](https://semver.org/) (minor while `0.x`). One note per landed branch lives in [docs/changelog/](docs/changelog/);
this file is the summary per version.

## [Unreleased]

### Changed

- The tool is named `brandkit` again, under the `evocaslab-` prefix: the Python package is `evocaslab-brandkit`
  (import `evocaslab_brandkit`), the CLI command is `brandkit`, the Rust crate is `evocaslab-brandkit` (lib
  `brandkit`). Generated names follow: `generated/brandkit-animate.js`, `data-brandkit-anim`,
  `data-brandkit-replay`, the DTCG extension key `dev.brandkit` (R-2611262105-f46c).

### Added

- `brandkit agent-help`: a plain-text page for AI agents (commands, flags, exit codes, the `--json` shapes).
- Every `--json` output (`check`, `resolve`, `report`, `migrate`) carries `schema_version` (now 1).
- The skill [skills/brandkit/SKILL.md](skills/brandkit/SKILL.md) and the README section "Use with AI agents".
- `dossier.yaml` and keyed user stories, checked by `dossier check`.

### Security

- Workflows pin the uv and just versions; the release build uses no cache. The `uv` install hint in `needs.yaml` is a
  link, not a piped installer.

## [0.2.0] - 2026-11-21

Set on 2026-11-21 and not bumped since, so it holds everything landed up to 2026-11-26; not tagged. Notes per branch:
[docs/changelog/](docs/changelog/).

### Added

- Commands `init` (also `--from` an existing app), `check`, `build`, `book` (page, `--fragment`, `--folio`),
  `resolve`, `report`, `migrate` and `dev` (the Explorations block).
- `check`: strict schema, WCAG contrast in light and dark, SVG rules, safe zones, reduced motion, a colour-vision
  check, self-hosted font checks, artwork licence fields, stale generated files.
- `build`: CSS and DTCG tokens, dark and one-colour SVGs, animated SVGs with a still frame, favicon, PNG and ICO through
  resvg; deterministic, only changed bytes are written.
- The brand book: one offline page with themes, languages, animations with Replay, downloads and an Explorations tab.
- JSON Schemas for `brand.yaml` (schema 1 and the pre-release schema 2), a Docker image, a golden corpus, CI workflows,
  the LICENSE and NOTICE, and the first step of a Rust port.

### Changed

- The tool is named `brandforge` (it was `brandkit`).

## [0.1.0] - 2026-11-21

First version: `init`, `check`, `build`, `preview`, `resolve`.
