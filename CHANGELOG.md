# Changelog

All notable changes. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions:
[SemVer](https://semver.org/) (minor while `0.x`). One note per landed branch lives in [docs/changelog/](docs/changelog/);
this file is the summary per version.

## [Unreleased]

### Fixed

- The `next:` line of `init`, `upgrade` and `family-update` prints commands with the directory, so they run as
  printed. The agent help and the skill list every command that writes files, and the README install line creates
  `~/.local/bin`.
- `check` refuses an `on*=` event handler attribute in any SVG of the kit, not only `readme-logo`.
- The README banner and the social cards draw with every font subset, so split Latin and Cyrillic files give no empty
  boxes. Animated colours stay in range when an easing overshoots. `book` works for a kit with no assets.
- The dark animated README logo recolours the animation's colours. `book` shows one card per animated asset and
  a declared favicon's own art. `check` asks for the default licence's text even when every asset overrides it.

### Added

- **Family members of a light kit:** `init --light --family <file>` writes a kit with only its name, tagline, letters
  and shape on top of a shared family file; `family-update` brings a vendored family file up to date and shows the diff.
- `report` lists marks of different repositories that look the same (letters, shape, near hue) and names a free choice.
- `init --light --preview` writes one offline page with colour and shape options at 16, 32 and 200 px, light and dark;
  `init --light --shape` picks the tile.
- **Motion:** `mark: {motion: draw|settle|pulse|none}` writes `mark-animated.svg` and an animated README banner that
  play once; reduced motion and the favicon stay still. A light kit of `profile: cli` draws unless it says `none`.
- **`upgrade`:** turns a light kit into a full one; the drawings become masters and the mark looks the same.
- **`install:`** in brand.yaml and `build --install`: copies of generated files (a docs favicon, the README header);
  `build --check` fails when a copy differs ([docs/changelog/2026-12-24-kit-modes.md](docs/changelog/2026-12-24-kit-modes.md)).

### Fixed

- `brand.yaml`, the generated files and the `install:` copies are replaced in one step (temporary file, then rename),
  so a crash or a full disk no longer leaves half a file.
- `build`, `book` and `frames` refuse a master whose path leaves the kit and its family folders, as `check` does.
- `family-update` no longer writes through a link that leads out of the vendored family folder.
- Files inherited from a family are found when a command runs from inside the kit (`check .`).
- `init --from-image` uses a `potrace` trace (it was always replaced by the placeholder disc), and a name with `&`, `<`
  or quotes gives valid SVG masters.
- `init --from` quotes a name that YAML would read as something else.
- `migrate` keeps `description`.
- A declared asset with `id: favicon` and an `animation` is written to `generated/favicon.svg`.
- `readme-logo` takes an animated lockup master that has a `viewBox` and no `width` or `height`.
- `resolve` names the generated file of a lockup whose text is drawn as paths.
- `check` judges the contrast of the favicon on a kit whose only mark is a `small-mark`, so such a kit may now get
  `mark-contrast`.
- `report` shows `errors`, not `ok`, for a kit that cannot be checked or built.
- `build` refuses an asset that takes the name of a written `-dark` or `-mono` variant, instead of writing one over the
  other.
- Two animation parts on one selector both play (the later one replaced the earlier).
- Composite glyphs are placed by their side bearing, like other glyphs.
- A light kit that uses `mark`, `small-mark` or `wordmark` for a file of another form no longer fails with "duplicate
  id": the drawn asset is named `drawn-mark` and so on.
- `init --from` goes on to the next colour source when `theme_color` is no hex colour.
- `readme-logo`: snippet paths start at the repository root for a kit in a subfolder; the dark logo of a master with its
  own dark block recolours the rest too; no contrast failure for text that is not drawn (no font).
- The preview header no longer recolours a mono or `dark: false` logo for dark.
- A key with `/` or `~` is named as written in a schema problem.
- `currentcolor` in any case is painted in the extension action icons and mono variants.
- A link with `&` in its address works in the brand book (it was escaped twice).
- `migrate` accepts a kit with an empty `voice:` or `cvd:` block.
- The contrast rule no longer takes a `color` set on an unrelated element as the value of `currentColor`
  ([docs/changelog/2026-12-26-small-wrong-results.md](docs/changelog/2026-12-26-small-wrong-results.md)).

### Changed

- `check` warns (`profile-missing`) on a kit that names no `profile:`, so `check --strict` fails on it; `init` always
  writes one.
- A release archive holds one binary: `evocaslab-brandforge` is a link to `brandforge`, so the download is half the size
  ([docs/changelog/2026-12-27-one-binary-in-the-archive.md](docs/changelog/2026-12-27-one-binary-in-the-archive.md)).
- The macOS release binaries are cross-built on Linux with cargo-zigbuild; no macOS runner is needed
  ([docs/changelog/2026-12-29-macos-cross-build.md](docs/changelog/2026-12-29-macos-cross-build.md)).
- The README is a short front page; the command table and the adoption steps are in [docs/usage.md](docs/usage.md)
  ([docs/changelog/2027-01-01-readme-front-page.md](docs/changelog/2027-01-01-readme-front-page.md)).

## [0.4.0] - 2026-12-24

The first tagged release. It also carries everything listed under 0.3.0, which was never tagged.

### Added

- **Light kit:** `mark: {colour: "#0B7285"}` with a name and a tagline is a whole `brand.yaml`. `build` makes the mark
  (letters on a tile), a wordmark, the favicon and the README header in light and dark, with no drawing and no font
  file; `init --light` writes the file. Kits without `mark:` do not change
  ([docs/changelog/2026-12-24-light-kit.md](docs/changelog/2026-12-24-light-kit.md)).
- The README has an "In plain words" section: what brandforge does without jargon, a three-command example and where
  the comparison breaks ([docs/changelog/2026-12-23-readme-plain-words.md](docs/changelog/2026-12-23-readme-plain-words.md)).

### Changed

- **Stricter `check`:** the mark and the favicon must show on the kit's `paper`, light and dark. When no colour of one
  reaches 1.5:1 it is the error `mark-contrast`; from there to under 3:1 it is a warning of the same code (a failure
  under `--strict`). A kit without a `paper` role gets the warning `mark-contrast-none`. Both limits are house rules
  (WCAG exempts logos). On a finding, give the mark a dark variant (`dark: true` or `dark_path`), add a plate, or
  change its colours or `paper`
  ([docs/changelog/2026-12-24-mark-contrast.md](docs/changelog/2026-12-24-mark-contrast.md)). Only what is really
  painted is judged; a drawing whose colours are not all known gets a "not judged" note (severity `note`, never a
  failure).
- **Stricter `check`:** a mark or favicon that draws nothing visible (empty, transparent, hidden, off the canvas or a
  speck at 32 px) is the error `mark-contrast`, with or without a `paper` role; before, it got a "not judged" note
  ([docs/changelog/2026-12-24-blank-mark.md](docs/changelog/2026-12-24-blank-mark.md)). An animated drawing whose still
  frame shows nothing keeps the note.

- The README says that no release binary is published yet and points to the install from a clone.
- The README is short: the reference moved, unchanged, to [docs/usage.md](docs/usage.md),
  [docs/configuration.md](docs/configuration.md) and [CONTRIBUTING.md](CONTRIBUTING.md).
- A master may carry its own `@media (prefers-color-scheme: dark)` block: `brandforge check` accepts a role's `dark`
  value there (and reports any other colour in the block), and the dark variant keeps the block as written instead
  of remapping its colours.

## [0.3.0] - 2026-12-22

Never tagged: these changes ship first in 0.4.0. They landed since 0.2.0 (never tagged either).
A banner font that lacks a glyph of the name or tagline is reported by `brandforge check` (`banner-glyph-missing`), and
split Latin and Cyrillic subsets complete each other when the banner is drawn.

### Added

- `brandforge check` warns, per language, on a tagline over 8 words, a tagline that repeats `description` (a new
  optional identity field), a mission or vision of more than one sentence and a mission over 35 words (`--strict`
  fails on them).
- `brandforge readme-logo`: animated light and dark logo SVGs, a 2x PNG fallback, a GIF for fade and colour
  animations, `<picture>` snippets, tag-pinned URLs for package registries, and checks on the set
  ([docs/readme-logo.md](docs/readme-logo.md)).
- `brandforge dev sketch`: three monogram mark candidates from letters, a shape and a palette, written as
  `development:` variants with a contact sheet
  ([docs/changelog/2026-12-22-dev-sketch.md](docs/changelog/2026-12-22-dev-sketch.md)).
- `report` also lists the profile banners and the 1280 x 640 social preview as must-have files of a `profile: org` kit
  ([docs/changelog/2026-12-22-dev-sketch.md](docs/changelog/2026-12-22-dev-sketch.md)).
- `icons.source` (schema 2: `outputs.app_icons.source`): the asset the touch icon and icon-192/512 are rendered from,
  used as drawn ([docs/changelog/2026-12-21-icons-source.md](docs/changelog/2026-12-21-icons-source.md)).
- `profile: org` for a GitHub organisation: the avatar must-have and `generated/github/profile-header.md`
  ([docs/changelog/2026-12-21-org-profile.md](docs/changelog/2026-12-21-org-profile.md)).
- `brandforge init --from-image logo.png`: colours from a raster logo mapped to roles with AA pairs, and a draft
  master traced with vtracer or potrace when installed
  ([docs/changelog/2026-12-21-init-from-image.md](docs/changelog/2026-12-21-init-from-image.md)).
- A kit with no mark of its own may declare `assets: []` and pass `brandforge check`
  ([docs/changelog/2026-12-21-mark-less-kit.md](docs/changelog/2026-12-21-mark-less-kit.md)).
- An Explorations variant `path` may be a PNG or JPG: the brand book embeds the picture on light and dark instead of
  needing an SVG ([docs/changelog/2026-12-19-explorations-raster-variants.md](docs/changelog/2026-12-19-explorations-raster-variants.md)).
- Release archives carry `THIRD-PARTY-LICENSES.txt`, the licence texts of the Rust crates linked into the binary.

### Changed

- The brand book's `.badge` and `.chip` styles now follow the chip rules (`inline-flex`, `max-width: 100%`,
  `min-width: 0`, `overflow-wrap: anywhere`, `.5rem` border radius) instead of `999px` pills so long labels wrap at
  320 px.
- The folio fragment (`book --folio`) no longer has the "Files" section; the brand book and `--fragment` keep it
  ([docs/changelog/2026-12-19-folio-unicode-range.md](docs/changelog/2026-12-19-folio-unicode-range.md)).
- Licence: the code is now `MIT OR Apache-2.0` (was MIT), copyright EvoCASLab; the name and logo are reserved
  (`TRADEMARKS.md`); release archives carry both licence texts
  ([docs/changelog/2026-12-19-licence-option-b.md](docs/changelog/2026-12-19-licence-option-b.md)).
- The command also ships as `evocaslab-brandforge`, and `--version` names the package.
- The README opens with one sentence on what brandforge is, then What / Why / How
  ([docs/changelog/2026-12-17-readme-masthead.md](docs/changelog/2026-12-17-readme-masthead.md)).

### Fixed

- A folio `sections:` include of single brand sections keeps the fragment's styles: each section of the
  `book --folio` fragment carries the scope class
  ([docs/changelog/2026-12-22-folio-section-scope.md](docs/changelog/2026-12-22-folio-section-scope.md)).
- SVG masters no longer fail `check` or `build` on a number after `Z`, compact arc flags (`a1 1 0 011 1`), a
  self-closing or prefixed root `<svg/>`, or `<svg` inside a comment; an entity declaration is an `svg-invalid` finding
  ([docs/changelog/2026-12-21-svgtools-crashes.md](docs/changelog/2026-12-21-svgtools-crashes.md)).
- `extends:` resolves symlinks before checking that the family file stays inside the repository.
- `book` checks that `book.downloads[].path` and `book.sections[].files` stay inside the kit (or its `extends:` family
  directories), refusing `../` and escaping symlinks.
- `with_dark_style` matches single-quoted `fill='...'` and `stroke='...'` attributes in addition to double-quoted ones.
- CSS `font-family` quoting escapes backslashes, and custom token values are checked so they cannot break out of a CSS
  property declaration.
- `book --folio` lists a font's `unicode_range`, so subset files of one weight no longer overlap, and lists a variable
  font's weight range instead of dropping the font
  ([docs/changelog/2026-12-19-folio-unicode-range.md](docs/changelog/2026-12-19-folio-unicode-range.md)).
- The `$id` of both brand.yaml JSON Schemas points at their place in `crates/brandforge/assets/` (the old URL returned
  404), and the README says how the schemas are maintained
  ([docs/changelog/2026-12-17-after-python-removal.md](docs/changelog/2026-12-17-after-python-removal.md)).

### Removed

- The Python reference package and its test suite; the Rust binary is the only implementation
  ([docs/changelog/2026-12-17-remove-python.md](docs/changelog/2026-12-17-remove-python.md)).

### Added

- The Rust loader words JSON Schema errors exactly like the Python tool
  ([docs/changelog/2026-12-16-rust-loader-schema-messages.md](docs/changelog/2026-12-16-rust-loader-schema-messages.md)).
- Releases ship the Rust binary for linux and macOS (x86_64, aarch64) with `SHA256SUMS`; the README installs from them,
  the Docker image runs the binary, and the crate embeds its own templates and schemas
  ([docs/changelog/2026-12-16-rust-cutover.md](docs/changelog/2026-12-16-rust-cutover.md)).
- The Rust binary has `brandforge check [--json] [--strict]`, matching the Python command's findings, text, JSON and
  exit codes ([docs/changelog/2026-12-16-rust-check-command.md](docs/changelog/2026-12-16-rust-check-command.md)).
- The Rust binary has `brandforge book` (alias `preview`): the offline brand book page, `--fragment` and `--folio`,
  byte-identical to the Python output
  ([docs/changelog/2026-12-16-rust-book-command.md](docs/changelog/2026-12-16-rust-book-command.md)).
- A method page for a kit's tagline, mission, vision and values:
  [docs/methodology/identity-statements.md](docs/methodology/identity-statements.md).
- Optional `values:` in brand.yaml (schema 2: `identity.values`): three to five values, each a word, one line and one
  behaviour; the brand book and the `design-md` export show them after mission and vision.
- A value may carry `costs` (what is given up for it, one line per language), shown in the book and the export.
- A kit with `extends:` lists 1-5 values of its own; the family's values are implied, never copied, and the brand book
  links to the family file. A brand without `extends:` still lists 3-5.
- Animation presets `fade-out`, `slide` and `colour`, the options `opacity` and `back`, and `loop` on an animation:
  parts of one target share a timeline, so a logo can load, light up in turn or swap in another element. The master
  stays the still frame; existing animations build as before. Examples in [examples/motion](examples/motion/).
- `still: end` or `still: <seconds>` on an animation: the frame shown under reduced motion and where nothing animates.
- `brandforge frames`: one self-contained page per animation with frames at even times, to review motion.
- `brandforge agent-help`: a plain-text page for AI agents (commands, flags, exit codes, the `--json` shapes).
- Every `--json` output (`check`, `resolve`, `report`, `migrate`) carries `schema_version` (now 1).
- The skill [skills/brandforge/SKILL.md](skills/brandforge/SKILL.md) and the README section "Use with AI agents".
- `dossier.yaml` and keyed user stories, checked by `dossier check`.
- `exports:` in brand.yaml (schema 2: `outputs.exports`) and `brandforge formats [--json]`: one module per export
  format under `src/brandforge/exporters/`; DTCG `tokens.json` is always on, nothing else ships yet.
- `check` warns `dark-look` when the dark variant turns the mark's background tile from dark to light or back; keep
  the colour with `colour_map`, or accept it with `assets[].accept_dark_look: true`.
- `generated/manifest.json` records the brandforge `version`; a `build` after an upgrade lists the files that are new.
- The text of a lockup master is drawn as paths from the kit's font into `generated/<id>.svg`, so the logo no longer
  depends on the viewer's fonts. `check` warns `lockup-no-font`, `lockup-glyph-missing` or `lockup-text-unsupported`
  and `<text>` is kept.

### Changed

- The [docs page](https://docs.evocaslab.com/brandforge/) shows install ways, a first run with real output, tasks and a
  reference, with navigation, a 404 page, `llms.txt` and a sitemap.
- The package is `evocaslab-brandforge` (the command and the import stay `brandforge`); the repo is
  `evocaslab/brandforge` (it was `evocaslab/brandkit`; GitHub redirects the old URL).
- The resvg override is `BRANDFORGE_RESVG`. `BRANDKIT_RESVG` is still read for this release, with a deprecation
  warning, and goes away in the next one.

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
