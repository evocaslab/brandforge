# Configuration: `brand.yaml`

The optional keys of a kit. How the commands use them: [usage](usage.md). To add or change a key of the tool
itself, see [the JSON Schemas](../CONTRIBUTING.md#the-json-schemas).

## Light kit (`mark:` in brand.yaml, optional)

For a tool or a library that has no logo drawing: a name, a tagline and one colour are the whole file.

```yaml
schema: 1
profile: cli
name: example-lint
tagline: Finds mistakes in example files.
mark: {colour: "#0B7285"}
```

`brandforge init . --light --name example-lint --tagline "Finds mistakes in example files." --colour "#0B7285"` writes
it (`--profile` defaults to `cli` and accepts `web`, `cli`, `library` or `docs`, not `org`). `build` then makes, next
to its usual outputs:

| File in `generated/` | What it is |
| --- | --- |
| `mark.svg`, `mark-dark.svg` | One to three letters on a tile in the brand colour. |
| `small-mark.svg`, `small-mark-dark.svg` | The first letter alone, larger: two letters blur in a 16 px browser tab. |
| `wordmark.svg`, `wordmark-dark.svg` | The mark and the name on one line. |
| `favicon.svg`, `favicon.ico` | From the small mark; the SVG follows the colour scheme. |
| `banner.svg`, `banner-dark.svg`, `readme-header.md` | The README header: paste the last one at the top of the README. |

All letters are outlines of the Inter semibold subset in the binary (OFL), so no viewer needs a font. `mark:` also
gives the README banner that font when the kit has no font file. The subset has Western European Latin (as in ISO
8859-1) and the Cyrillic of Ukrainian, Russian, Belarusian, Bulgarian, Serbian and Macedonian; not, for example, the
Polish ł, the Turkish İ, Greek or arrows. For a name or tagline with such a character `init --light` and `build` print
a warning: there is no wordmark (`wordmark-glyph-missing`, for the name), and the banner shows an empty box
(`banner-glyph-missing`). `check` reports both.

**The mark.** All keys of `mark:` are optional.

| Key | Default |
| --- | --- |
| `colour` | Without it the kit needs its own `primary` role. |
| `letters` | The first letters of the first and the last word of the name (`example-lint`: EL), or the first two of a single word. |
| `shape` | One of `rounded`, `circle`, `hexagon`, `leaf`, `shield`, picked from the name and always the same for it; `square` only when asked for. |

| `motion` | `draw`, `settle`, `pulse` or `none`; `draw` for `profile: cli`, `none` otherwise ([Motion](#motion)). |

**Choosing first:** `brandforge init . --light --preview --name … --tagline …` writes no kit, only
`brandforge-options.html`: every shape in a few colours (yours first with `--colour`), at 200, 32 and 16 px, light and
dark, with the `mark:` line of each. The page loads nothing from the network. Delete it when you have chosen.

Two tools with the same letters and colour get different tiles in four of five cases; when they do not, set `letters`
or `shape`.

**The colour** must read at 4.5:1 on the light paper, as a link and under the white letters. A paler one is refused,
and the message names the nearest darker value of the same hue that passes. The dark value is made from it: lighter,
until it reads at 7:1 on the dark paper.

**What is left out** gets a default: one language (`en`; `name`, `tagline`, `description`, `mission` and `vision` may
be plain text in it), the tagline as mission and vision, the roles `paper`, `surface`, `ink`, `muted`, `primary` and
`on-primary`, and their contrast pairs. Any other key of this page can be added, and `roles` of your own win over the
default ones. `check` still warns `licence-missing` until the kit has a `legal:` block. A `cli`, `library` or `docs` kit
with a generated mark gets no browser extension icons.

**A mark of its own later:** add a master SVG with `form: mark` to `assets`. It replaces the generated mark; the
colours and the font stay. The generated small mark and wordmark go too, so draw a `small-mark` or a `lockup` if you
use them.

- To start from the generated drawing, copy it to `masters/` first. `build` deletes what it did not make in
  `generated/`, so with `mark:` an asset path in that directory is refused.
- `letters`, `shape` and `motion` do nothing beside a drawn or inherited mark; `build` and `check` say so (`mark-keys-unused`).
- `build` then also writes the browser extension icons (`generated/extension/`) in a `cli`, `library` or `docs` kit, as
  for any kit with a drawn mark.

### Motion

With a motion, `build` also writes `mark-animated.svg`, `banner-animated.svg` and `banner-animated-dark.svg`, and
`readme-header.md` shows the animated banners. It plays once and never loops. With reduced motion, or where an SVG is
not animated, the reader sees the still drawing. `mark.svg`, the favicon and the social cards stay still.

`draw` draws the outlines of the tile and the letters and then fills them; `settle` turns the letters into place;
`pulse` grows them once.

### From light to full

`brandforge upgrade .` copies the generated mark, small mark and wordmark to `masters/`, unchanged, and writes into
`brand.yaml` what `mark:` had filled in (roles, pairs, texts, assets, and the built-in font as files of the kit), so
the mark looks as before and every part is yours to edit. `--dry-run` prints the diff. Comments are not carried over
(the old file is in git), and `mark.motion` ends: declare an [`animation:`](#animation-animation-on-an-asset) on the
asset if the mark should still move.

`mark:` needs `schema: 1`, and `migrate` refuses such a kit. The short form has its own JSON Schema for editors,
`crates/brandforge/assets/brand.schema-light.json`; the filled-in file is checked against the schema-1 one.

## `schema: 2` (pre-release)

> **Pre-release.** The `schema: 2` file shape may still change until the first public tag. `schema: 1` stays the
> documented, stable shape; the tool reads both and works on one internal model.

`schema: 2` groups the file by what each block is for: `languages` and `default_language`, then `identity` (name,
tagline, mission, vision, optional [`values`](#values-values-in-brandyaml-optional), [`voice`](#voice-voice-in-brandyaml-optional)), `tokens` (`palette` primitives, semantic `colour` roles, `type.families` and `required_chars`,
`custom` non-colour tokens, `colour_map`), `assets`, `outputs` (`app_icons.background_role`, `exports`), `checks` (`pairs`, `cvd`,
`budgets`), `book` and `development`. A role's `light` and `dark` are a `#RRGGBB` literal or an alias
`{palette.teal-700}`; an alias to an unknown palette entry fails. Its JSON Schema is `crates/brandforge/assets/brand.schema-2.json`
(`brand.schema.json` beside it stays the schema-1 file); both are embedded in the binary. Model
errors name the schema-2 path (`tokens.colour.primary.light`, `checks.pairs`). `profile` and `extends` sit at the top
level in both schemas. Not in the file yet (designed, not built): the type scale, `outputs` beyond `app_icons` and
`exports`.

## Values (`values:` in brand.yaml, optional)

How to write and review the tagline, mission, vision and values:
[Tagline, mission, vision and values](methodology/identity-statements.md).

`check` warns (so `--strict` fails), per language, on a tagline over 8 words or equal to the optional `description`
field, on a mission or vision of more than one sentence, and on a mission over 35 words.

Three to five values, each with a word, one line, and one behaviour that shows it, in every language of the kit. The
brand book shows them after the mission and the vision; fewer than three or more than five is refused. Schema 1 takes
the key at the top level, schema 2 under `identity`.

A kit with `extends:` (a product kit) lists one to five values of its own: the family's values are implied, never
copied, and the book links to the family file. A list of six is refused everywhere.

A value may add `costs`: one line per language saying what is given up for it. The book and the `design-md` export
show it. It is optional.

```yaml
values:
  - word: {en: Clarity}
    line: {en: Simple, documented, reproducible.}
    behaviour: {en: So we show real output on every docs page.}
    costs: {en: We ship fewer features per release.}  # optional
  # ... two to four more
```

## Family kits (`extends:` in brand.yaml, optional)

A kit can inherit a family brand file and override parts of it. A library of the Example Co family needs only:

```yaml
schema: 1
name: {en: Example Lib, uk: Приклад Бібл}
profile: library
extends: ../family/brand.yaml   # relative to this file, inside the repository
```

The kit inherits everything of the family file (roles, pairs, fonts, assets and masters, legal, book, ...) and
overrides it by these rules (one pure function, `crates/brandforge/src/inherit.rs`):

- maps merge by key, recursively (`roles: {primary: {light: "#123456"}}` keeps the family's `dark`);
- scalars and lists replace; a list is never appended to (`assets:` in the kit replaces the family's whole list);
- an explicit `null` unsets a key (`legal: null` drops the family's licence block);
- the merged result is checked like any kit: an unknown key, a bad value or a broken reference (a pair naming an
  unknown role) is an error of the kit, wherever it was written.

The value is a relative path to a file in the same repository (vendor the family file in; there is no URL fetch). A
family may extend another (a chain). A URL, an absolute path, a path whose `..` leaves the repository (the nearest
parent with `.git`; without one, the kit's parent directory), a missing family file, a cycle, or a family with another
`schema:` version is a configuration error: `check` reports it and `build` refuses. A kit and its family must use the
same `schema` version (`migrate` refuses a kit with `extends:`; convert the kit and its family files together).

**A light kit of a family.** The family file holds the colours, the legal block and whatever else is shared; a member
has only its name, tagline, letters and shape:

```bash
brandforge init . --light --family ../family/brand.yaml --name example-lib --tagline "Reads example files."
```

A family file inside the repository is named in `extends:`. A family file from elsewhere (its own repository) is copied,
with the files it names beside it, into `brand/family/` and that copy is named; `build` never fetches anything. When the
family changes, run in the member:

```bash
brandforge family-update . --from ~/family-repo/brand/brand.yaml
```

It prints the diff of every copied file and writes it; `--dry-run` only prints. A result that does not load is rolled
back.

**Inherited files.** A path written in a family file (asset `path` and `dark_path`, font `files[].path` and
`license_file`, `legal.license_file` and `legal.assets.*.license_file`, `book.downloads[].path`, `book.sections[].files`,
`development` variant `path`) is relative to that family file's directory. Before the merge, these values are rebased
onto the kit (`masters/mark.svg` in `../family/brand.yaml` becomes `../family/masters/mark.svg`), so `build`, `check`,
the book and the banner open them as usual. The family directories of the chain count as part of the kit: a path may
point into them (font paths and `check`'s "inside the kit" rules accept them), but nowhere else, and a kit without
`extends:` keeps the strict rules. Paths under `generated/` are not rebased: they name the output of the kit being built.
Generated files always go to the kit's own `generated/`; the family's directory is never written.

## Kit profile (`profile:` in brand.yaml)

`profile: web | cli | library | docs | org` says what the kit is for (top level in schema 1 and schema 2; default `web`, so a
kit without the key behaves as before). Name it: `check` warns (`profile-missing`, so `--strict` fails) on a kit that
does not, and `init` always writes it (`init --light --profile` defaults to `cli` and accepts `web`, `cli`, `library`
and `docs`; passing `org` exits with a usage error). It picks the must-haves that `report` lists as missing (one table,
`must_haves` in `crates/brandforge/src/report.rs`):

| Profile | Must-have master forms | Must-have files in `generated/` |
| --- | --- | --- |
| `web` | `mark`, `maskable` | `favicon.svg`, `favicon.ico`, `png/apple-touch-icon.png`, `png/icon-192.png`, `png/icon-512.png`, `png/icon-maskable-512.png`, `tokens.css` |
| `cli` | `mark` | `favicon.svg`, `tokens.css` |
| `library` | `mark` | `favicon.svg`, `tokens.css` |
| `docs` | `mark` | `favicon.svg`, `favicon.ico`, `tokens.css` |
| `org` | `mark`, `circle-safe` | `favicon.svg`, `png/avatar-1024.png`, `banner.svg`, `banner-dark.svg`, `github/profile-header.md`, `png/social-1280x640.png`, `tokens.css` |

A GitHub organisation kit (`profile: org`) gets the 1024 px opaque avatar (from the `circle-safe` master), the light and
dark profile banner, `generated/github/profile-header.md` (a `<picture>` with alt text for the profile README, kept
current by `build --check`) and the 1280 x 640 repository social preview.

A `cli` or `library` kit needs no maskable icon, apple-touch icon or web-manifest icons; `check` never requires a form,
so such a kit passes `check --strict`. `build` still writes every output the masters allow.

**Marks that look the same.** `brandforge report` also lists generated marks of different kits that have the same
letters and shape in near colours (hues under 30 degrees apart, or both grey), and names a shape, or else other letters,
that is still free.

## Installed copies (`install:` in brand.yaml, optional)

A README header or a docs favicon is a copy of a generated file. Declare the copies and brandforge keeps them:

```yaml
install:
  - {from: favicon.svg, to: docs/favicon.svg}
  - {from: readme-header.md, to: README.md}
```

`from` is a file of `generated/`, `to` a path from the repository root. `brandforge build . --install` writes the copies,
and `brandforge build . --check` fails when one differs (`stale copy docs/favicon.svg`). A Markdown file copied into a
Markdown file replaces only what stands between these two lines, which you put in once:

```markdown
<!-- brandforge:begin -->
<!-- brandforge:end -->
```

A destination outside the repository, inside `generated/`, or a link is refused.

## Colour-vision check (`cvd:` in brand.yaml, optional)

`check` simulates protanopia, deuteranopia and tritanopia (Machado, Oliveira & Fernandes 2009, severity 1.0, in linear
RGB) and warns (`cvd-indistinct`, a failure under `--strict`) for every pair of roles in a group whose CIEDE2000
distance is under the minimum, per simulation and for the light and dark sets. Without a `cvd:` block the group is
`success`, `warning`, `danger`, `info` (those that exist) and `primary`, with a minimum of 10.

```yaml
cvd:
  groups: [[success, warning, danger], [primary, accent]]  # roles that must stay distinguishable
  min_delta_e: 10                                           # CIEDE2000, default 10
```

`book` shows each pair as swatches with hex values and the distance, normal and simulated, labelled with text.
A pair under the minimum should differ by an icon or a label too, not by colour alone.

## Export formats (`exports:` in brand.yaml, optional)

Other tools read a brand in their own formats. Each format is one exporter (`crates/brandforge/src/exporters/`) with a name, the spec version it targets and its output files under `generated/`; `brandforge formats`
lists them. `dtcg` (`tokens.json`, W3C DTCG 2025.10) is always on. The others are opt-in: name them under `exports:`
(schema 1: top level; schema 2: `outputs.exports`, beside `app_icons`, since both are build targets):

```yaml
exports: [dtcg]   # schema 2: outputs: {exports: [dtcg]}
```

The default is none, so a kit without the key (or with `exports: []`) builds the same bytes as before; naming an
always-on format is allowed and changes nothing. An unknown name or a name listed twice is a config error that lists
the known names; the JSON Schemas hold them as an enum, so an editor completes them. A format never writes outside
`generated/` and never writes a file another output writes; `build` refuses both.

| Format | Output | Spec | Default |
| --- | --- | --- | --- |
| `dtcg` | `generated/tokens.json` | W3C DTCG 2025.10 | always on |
| `brand-yml` | `generated/_brand.yml` | [brand.yml](https://posit-dev.github.io/brand-yml/) (Posit; Quarto 1.6.37 schema) | opt-in |
| `vale` | `generated/vale/` from [`voice:`](#voice-voice-in-brandyaml-optional) | Vale 3 styles and vocabularies | opt-in |
| `design-md` | `generated/DESIGN.md` | [DESIGN.md](https://github.com/google-labs-code/design.md/blob/main/docs/spec.md) (Google Labs) `alpha` | opt-in |

**`vale`** writes a Vale style named `Brand` and a vocabulary named `Brand` (it needs a `voice:` block; without one,
listing it is a config error). Each file is written only when the voice has something for it:

- `generated/vale/Brand/Banned.yml`: banned words with a `use`, as an `extends: substitution` rule (`swap: {word:
  use}`, `level: error`, `ignorecase: true`, message "Use '%s' instead of '%s' (brand voice).");
- `generated/vale/Brand/BannedWords.yml`: banned words without a `use`, as an `extends: existence` rule (`tokens:`,
  `level: error`, `ignorecase: true`);
- `generated/vale/config/vocabularies/Brand/accept.txt`: the `spellings`, one per line (Vale's `Vale.Terms` then
  flags other capitalisations, `Vale.Spelling` accepts them).

Vale reads each word as a regular expression, so regex characters are escaped (`e.g.` becomes `e\.g\.`). Vale has no
per-language scope, so the banned words of every language share one rule; a word banned in two languages is written
once, with the replacement of the first language in `languages:`. A Cyrillic banned word is matched too (CI runs the
export through Vale 3.30.0 with one, and the `design-md` export through `@google/design.md` 0.4.0). Use it from the app
repo's `.vale.ini`:

```ini
StylesPath = brand/generated/vale
MinAlertLevel = suggestion
Vocab = Brand

[*.md]
BasedOnStyles = Vale, Brand
```

`vale docs/` then reports `Brand.Banned` errors ("Use 'use' instead of 'utilize' (brand voice).").

```text
$ brandforge formats
dtcg  always on  W3C Design Tokens Format Module (DTCG) 2025.10
  outputs: generated/tokens.json
  Colour roles (light and dark), font families, self-hosted fonts and typed custom tokens.
  https://www.designtokens.org/tr/2025.10/format/
brand-yml  opt-in  brand.yml (Posit) Quarto 1.6.37 schema
  outputs: generated/_brand.yml
  Quarto and Shiny brand file: name, logos (light and dark), colour palette and theme, self-hosted fonts.
  https://posit-dev.github.io/brand-yml/
vale  opt-in  Vale styles and vocabularies 3
  outputs: generated/vale/Brand/Banned.yml, generated/vale/Brand/BannedWords.yml, generated/vale/config/vocabularies/Brand/accept.txt
  voice: banned words as error rules (substitution or existence) and the spellings as an accept vocabulary.
  https://vale.sh/docs/styles
design-md  opt-in  DESIGN.md (Google Labs) alpha
  outputs: generated/DESIGN.md
  Design system file for coding agents: colour, typography and motion tokens, plus voice and do's and don'ts.
  https://github.com/google-labs-code/design.md/blob/main/docs/spec.md
4 format(s), 3 opt-in (list them under `exports:` in brand.yaml)
```

`brand-yml` writes the `_brand.yml` that Quarto and Shiny read; point Quarto at it (`brand: brand/generated/_brand.yml`
in `_quarto.yml`) or copy it next to your project. Paths in it are relative to `generated/`. What it holds:

| brand.yaml | `_brand.yml` |
| --- | --- |
| `name` (default language) | `meta.name` (brand.yaml has no web address, so no `meta.link`) |
| still assets: small mark (else mark), mark, lockup (else mark) | `logo.small`, `logo.medium`, `logo.large`, each `{light, dark}` when a dark file exists, naming `logo.images` entries (`path`, `alt` = the name) |
| `roles.*.light` | `color.palette.<role>` (dark values are not exported: brand.yml has one colour set) |
| roles `ink`, `paper`, `primary`, `muted`, `surface-sunken`/`surface`, `success`, `info`, `warning`, `danger`, `primary-text` | `color.foreground`, `background`, `primary`, `secondary`, `tertiary`, `success`, `info`, `warning`, `danger`, `link`, naming the palette entry (the hex value when the role is named like a theme key) |
| `fonts.*.files` (self-hosted) | `typography.fonts` (`source: file`, one entry per family, `path`, `weight` 100 to 900, `style`) |
| font roles `body`/`sans`, `display`/`heading`, `mono`/`code` | `typography.base`, `headings`, `monospace` (`family`) |

Keys the kit cannot fill are left out. The tests compare the output byte for byte with recorded files; brand.yml's
published JSON Schema is vendored in `tests/fixtures/brand-yml/` (MIT, source and version in its `SOURCE.md`).

`design-md` writes `generated/DESIGN.md` for coding agents (Google Labs DESIGN.md, spec version `alpha`): YAML front
matter with the tokens, then Markdown sections in the spec's order. Copy or link it to the app repo's root. The first
front matter line is a YAML comment saying the file is generated.

| brand.yaml | `DESIGN.md` |
| --- | --- |
| `name`, `tagline` (default language) | `version: alpha`, `name`, `description`; `## Overview` adds mission and vision |
| `roles` | `colors`: a role with the same light and dark value at the top level, the others under `light` and `dark` (same names in both); `## Colors` lists each with its meaning |
| `fonts` | `typography.<role>` (`fontFamily`) and `<role>-<weight>` (`fontWeight`) per numeric weight of its files; `## Typography` gives the CSS stack, licence and file paths |
| `tokens.rounded`/`radius`/`radii`, `tokens.spacing`/`space` | `rounded`, `spacing` (px/em/rem; spacing also numbers), with `## Shapes` and `## Layout` |
| `tokens.motion`/`duration`/`durations` | `motion.<name>.duration` in ms, with `## Motion` |
| `pairs` | `components.<bg>-<fg>` (and `<bg>-<fg>-dark` when a role differs by mode) with `backgroundColor`/`textColor` as references (`{colors.<role>}` or `{colors.light.<role>}`/`{colors.dark.<role>}`), so `design.md lint` checks their contrast; `## Components` names each pair's kind, level and use |
| `voice:` | `## Voice & Content Strategy` (personality as "plain, not bland", spellings, banned words per language) and `## Do's and Don'ts` (`- Do:` / `- Don't:` lines); both left out without a `voice:` block |

A token value the spec cannot type is left out, and so is an empty category or section. The tests compare the file byte for
byte with recorded files; to check it against the spec, run `npx @google/design.md lint generated/DESIGN.md`.

`brandforge formats --json` prints `{"schema_version", "formats": [{"name", "spec", "spec_version", "url",
"always_on", "outputs", "note"}]}`.

## Voice (`voice:` in brand.yaml, optional)

How the brand writes, as checkable rules (schema 1: top level; schema 2: `identity.voice`; `migrate` moves it). Tone
stays prose: write it in a `book.sections` file. Every part is optional:

```yaml
voice:
  personality:   # an adjective and the opposite it must not slide into, per language
    - {is: {en: plain, uk: простий}, not: {en: bland, uk: прісний}}
  do_dont:       # a rule as a pair of examples, per language
    - do: {en: Save your changes., uk: Збережіть зміни.}
      dont: {en: Your changes can be persisted by clicking here., uk: Ваші зміни можуть бути збережені натисканням тут.}
  banned:        # per language code; `use` is the replacement to suggest (optional)
    en:
      - {word: utilize, use: use}
      - {word: synergy}
  spellings: [Example Co]   # product names exactly as written
```

`personality[].is` and `.not` and `do_dont[].do` and `.dont` need a text for every language, like the other texts.
`banned` keys must be languages of the kit; a word listed twice in one language (ignoring case) is an error. No text,
word or spelling may be empty or start or end with a space, and a spelling may not repeat. The book shows a "Voice
rules" section (personality, do and don't, the banned words of the shown language, the spellings), and the
[`vale` export](#export-formats-exports-in-brandyaml-optional) turns the banned words and spellings into a Vale style.

## Brand-book sections (`book:` in brand.yaml)

All optional and per language: `story` (naming rationale), `candidates` (assets with a note), `usage` (clear space,
minimum sizes, do and don't examples; a rule's `background` is a colour role, and an unquoted `on:` key is read as the
same), `downloads` (files, with data URIs in fragments), custom `sections` read from per-language `book/*.md` files
(a safe Markdown subset), and `footer`. `audience: client` makes a client-facing book: no generated footer, no
developer sections (fallback picks, file list) and no file paths on cards.

## Animation (`animation:` on an asset)

`build` writes `generated/<id>.svg` from the still master plus presets: `draw-in`, `fade`, `settle-rotate`, `spin`
(direction, speed, spin-up, settle, end), `pulse`, replay on hover or focus, and a total duration. Targets are `#id` or
`.class` inside the master. Every effect sits inside `@media (prefers-reduced-motion: no-preference)`, so reduced motion
shows the still frame. `generated/brandforge-animate.js` is a small loader that replays an animation inside an `<img>`.
`check` reports a missing reduced-motion block (`reduced-motion-unguarded`) and unknown targets (`animation-invalid`).
A reduce block that starts only opacity animations (a fade or a pulse) is allowed: it is not motion.
`draw-fill` draws an outline, fades the fill in, then fades the outline out (the target needs `stroke`, `stroke-width`
and `stroke-opacity="0"`, and ends on the still). An asset's optional `note:` says where it is used.

### Sequences: `fade-out`, `slide`, `colour`, `back`, `loop`

These presets share one timeline per target, so several parts on the same target follow each other (light, hold, leave).
Between two parts the value holds; where the next one starts from another value, it jumps. `duration` of the animation
is the whole timeline, and a part without its own `duration` runs to its end.

| Preset or option | Does | Fields (defaults) |
| --- | --- | --- |
| `fade` | opacity up to 1 | `opacity`: start at (0) |
| `fade-out` | opacity down from 1 | `opacity`: end at (0) |
| `slide` | moves between two offsets | `from_offset`, `to_offset`: `[x, y]` in viewBox units (`[0, 0]`); one is needed |
| `colour` | changes `fill` and `stroke` | `from_colour`, `to_colour`: `#RRGGBB` (the element's own); one is needed |
| `back: true` | there in the first half, back in the second | on the four presets above |
| `loop: true` | repeats the whole timeline for ever | on the animation; only the four presets above, no `replay` |

- **The master is the still frame** unless the animation picks another with `still` (below). To bring in another element
  (a check mark for the parts), put it in the master with `opacity="0"` and `fade` it in while the others `fade-out`.
- Without `loop` the animation stays on the last value of each timeline: make it match the master.
- `colour` needs a hex `fill` or `stroke` attribute on the targeted element itself. Make a grey start colour a role, so
  the dark variant remaps it.
- Use one selector per element: two selectors that match the same element are refused.
- Put `ease: "cubic-bezier(.3,1.5,.6,1)"` on a `slide` for an overshoot.

### The still frame: `still`

`still: end` or `still: <seconds>` on an animation picks what is shown under reduced motion and wherever nothing
animates, so a "passed" animation can show its check without a second master:

```yaml
animation:
  duration: 3.2
  still: 2.9        # or: end (the state at `duration`)
  parts: [...]
```

`build` writes that moment as plain CSS rules in the animated SVG, outside any media query; the animation overrides them
while it runs. Without `still` the output is unchanged. Opacity and colour are widely supported; a still that needs
`translate`, `rotate` or `scale` needs a renderer with CSS transforms (browsers have them). PNG, ICO and favicon exports
are still made from the master.

### Reviewing motion: `brandforge frames`

`brandforge frames <dir> [--out brandforge-frames] [--count 12]` writes `<out>/<asset id>.html` for every asset with an
`animation:`: frames at even times (a loop leaves out its end, which equals its start) and the still frame. Each page is
self-contained, with no script; the browser draws each frame from the animation paused at that time.

[examples/motion](../examples/motion/) has a synthetic master and five declarations: an opening, a loading wave, a run
that ends in a check mark, and a passed and a failed progress.

The book's Animation section lists every `animated: true` asset in its own large cell (light and dark `<img>`s, so the
CSS of one animation cannot touch another), with its note, whether it plays once or loops, its size, and a Replay button
named after the asset in both languages. Each animation plays once when scrolled into view. Under reduced motion the
cell shows the still end frame and a note; Replay then plays a short, single run. The fragment carries one small inline
script (no network, no namespace use); print and `#still` show the end frame.

## Explorations (`development:` in brand.yaml, optional)

Open brand choices as data in git: a name, a mark, a colour still being weighed. `brandforge book` shows them in a
second tab, "Explorations" (a `tablist`; arrows, Home and End move; `#dev` or `#explorations` in the URL opens it; `book.development_label: {en: ..., uk: ...}` renames it; the language switch
applies to titles and comments). The Brand tab is unchanged, and print shows only the Brand tab. A book with
`audience: client` hides the tab unless `book.show_development: true`. The embeddable fragment has no tab.

```yaml
development:
  items:
    - id: mark-tail
      title: {uk: Хвостик знака, en: Mark tail curl}   # one text per language
      kind: mark          # name | mark | lockup | colour | type | image | animation | copy
      status: exploring   # idea | exploring | candidate | chosen | rejected
      pick: round         # optional: the leading variant, marked in the book
      became: mark        # only for status chosen, and then required: the asset id it became
      variants:           # exactly one of path (an .svg, .png or .jpg in the kit) | colours (name: "#hex") | text
        - {id: round, label: Round, author: Ana, date: "2026-11-20", path: dev/round.svg}
      comments:           # text is at most 2000 characters; a string, or one text per language
        - {id: c1, author: Bo, date: "2026-11-21", text: Reads better at 16 px.}
        - {id: c2, author: Ana, date: "2026-11-22", reply_to: c1, text: Agreed.}
```

Items are grouped by status with counts. Each variant is shown on a light and a dark background by the same renderer as
the asset cells (an animated SVG keeps its own reduced-motion guard), with author, date and a pick marker. Filter chips
(kind, status) narrow the list when script runs; without script both tabs are shown one after the other. `check` fails
on an unknown status or kind, a comment without a date, a `chosen` item with no `became` (or an unknown asset), a
duplicate id, an unknown `pick` or `reply_to`, and a variant file that is missing, leaves the kit, is not an SVG, PNG or
JPG, or is an SVG that animates without a `prefers-reduced-motion` guard. A PNG or JPG (an original drawing, say) is
embedded as it is, so it looks the same on both backgrounds and keeps its metadata (strip location data from a photo
before adding it); its `label` is the alt text.

Edit it by hand or with helpers that rewrite only this block (order kept, the rest of the file untouched, the whole
file validated before it is written):

```console
$ brandforge dev add-item brand --kind mark --title "Mark tail curl" --status idea mark-tail
$ brandforge dev add-variant brand mark-tail round --label Round --author Ana --path dev/round.svg --pick
$ brandforge dev comment brand mark-tail --author Bo --text "Reads better at 16 px." --reply-to c1
$ brandforge dev set-status brand mark-tail chosen --became mark
```

`dev sketch` drafts mark candidates from a brief: 1 to 3 letters, a tile shape and a palette of role names or `#RRGGBB`
colours.

```console
$ brandforge dev sketch brand monogram --letters EO --author Ana --shape hexagon --palette primary,paper,accent
```

It writes three SVGs (solid tile, outlined tile, tile with a bar) to `brand/dev/monogram/`, adds them as variants of the
`monogram` item and writes `brand/dev/monogram/sheet.html`, a contact sheet on light and dark at 128, 32 and 16 px. The
letters are outlines of the Inter semibold subset built into the binary (OFL). The same brief writes the same bytes.

A sample block is in [`examples/development.yaml`](../examples/development.yaml).

## Colour overrides, dark masters, extra tokens

- Roles that share a light value but differ in dark give a `colour-map-ambiguous` warning; the first role wins. Settle
  it with `colour_map: {"#0F766E": primary}` (hex or role to hex or role) at the top level or per asset
  (`assets[].colour_map`).
- `assets[].dark_path: masters/mark-night.svg` uses a hand-made dark master instead of a remap.
- `check` warns `dark-look` when the mark's background tile (a first shape at least 80% of the viewBox with something
  drawn on it) turns from dark to light, or back, in the remapped dark variant (contrast between the two colours 3:1 or
  more). Keep the tile with `colour_map: {"#0F766E": "#0F766E"}` on the asset, give a `dark_path` master, or accept
  the change with `assets[].accept_dark_look: true`.
- `tokens:` holds non-colour tokens, for example `radius: {sm: 4px}` and `weight: {bold: 700}`. A group name starts
  with a letter; a token name inside it may start with a digit (`space: {"1": 4px}`, `text: {2xl: 2.25rem}`; quote a
  bare number in YAML). They become `--radius-sm: 4px;` in `tokens.css` and a `radius` group in `tokens.json`. `tokens.json` is valid W3C DTCG 2025.10:
  colours are colour objects (`{colorSpace: srgb, components, hex}`), and a custom value gets a `$type` (`4px` and `1rem`
  are `dimension`, `200ms` and `1s` are `duration`, a bare number is `number`). A value no DTCG type fits (for example a
  shadow string) stays in `tokens.css` only.

## Artwork licence and trademark (`legal:` in brand.yaml)

Copyright on the logo files and the trademark in the name are two layers; `legal:` records both.

```yaml
legal:
  owner: Example Co
  artwork_license: LicenseRef-All-Rights-Reserved   # an SPDX id (CC-BY-4.0) or LicenseRef-<name>
  license_file: legal/all-rights-reserved.txt       # the text of a LicenseRef- licence, inside the kit
  assets: {mark: {artwork_license: CC-BY-4.0}}      # optional per-asset override
  trademark: {en: "...", uk: "..."}                 # notice per language
```

`check` warns `licence-missing` without a `legal:` block (so `--strict` fails) and errors `licence-text-missing` when
a `LicenseRef-` licence has no text file in the kit. `build` writes `generated/REUSE.snippet.toml`
(`[[annotations]]` for the masters and `brand/generated/**`; paste it below `version = 1` in the repo's `REUSE.toml`,
and put each `LicenseRef-` text at `LICENSES/<id>.txt`). The book gets a "Use of the name and logo" section.

## Self-hosted fonts (`fonts:` in brand.yaml)

```yaml
required_chars: null          # optional; default: Latin letters, the Ukrainian alphabet (ґ є і ї) and the apostrophe ’
fonts:
  sans:
    family: Example Sans
    fallback: [system-ui, sans-serif]
    license: OFL-1.1
    license_file: fonts/OFL.txt   # relative to the kit; required by `check` for an OFL font that has files
    required_chars: null          # optional per-font override
    files:
      - path: fonts/ExampleSans-Regular.woff2   # relative to the kit, woff2 only
        weight: 400                              # a number, or a range such as "100 900" for a variable font
        style: normal                            # normal | italic
        unicode_range: "U+0000-00FF, U+0131"     # optional; also limits the glyph check to that range
```

- `build` writes one `@font-face` per file into `generated/tokens.css` (`font-display: swap`) and a `fonts` group into
  `tokens.json`: each font is a `fontFamily` token (`$value: [family]`) whose `$extensions["dev.brandforge"]` holds the
  files (`path` relative to the kit, `url` relative to `generated/`) and the licence.
- Path rule: the url is `../<path>`, relative to `tokens.css`. It works when `tokens.css` is served next to the kit
  (`brand/generated/tokens.css` with `brand/fonts/...`). If you copy `tokens.css` elsewhere, copy the `fonts/` folder
  so that `../fonts/` still resolves from it, or serve both under one prefix.
- `book` embeds the files as base64 `data:` URIs (the book stays one file, no network) and prints the embedded
  size; base64 makes the page about a third larger than the files. Keep the files subsetted.
- `check` reports `font-file-missing`, `font-not-woff2`, `font-license-missing`, `font-glyphs-missing` (per file, with
  the missing characters; each file is checked only against its `unicode_range`) and `font-unreadable`.
