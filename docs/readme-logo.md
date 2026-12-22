# README logo set

`brandforge build <dir>` then `brandforge readme-logo <dir>`.

## Files

| Part | File (in the kit) | Written by |
| --- | --- | --- |
| Static SVG, light and dark | `generated/banner.svg`, `generated/banner-dark.svg` | `build` |
| Social card, 1280x640 | `generated/png/social-1280x640.png` | `build` |
| Animated SVG, light and dark | `readme-logo/logo-animated.svg`, `logo-animated-dark.svg` | `readme-logo` |
| 2x PNG fallback, on an opaque plate | `readme-logo/logo-fallback-2x.png` | `readme-logo` |
| GIF fallback (only some animations) | `readme-logo/logo-animated.gif` | `readme-logo` |
| `<picture>` snippets, paths from the repository root | `readme-logo/snippet.md`, `snippet-animated.md` | `readme-logo` |

- The logo is the banner composition: mark, name and tagline, the text drawn as paths. A designed lockup asset is not
  used.
- The animated logo moves the kit's animated asset (an `animated: true` master or an `animation:` preset) inside that
  composition. A kit with none gets a short fade-in. Motion stops under `prefers-reduced-motion`; the fade only runs
  without it.
- GIF: written only when every `animation:` part is `fade`, `fade-out` or `colour` and the file is at most 200 kB. The
  PNG rasteriser runs no CSS animation and draws the other presets wrong. A GIF of a one-shot animation plays once and
  holds its last frame; its first frame may be faint, so the PNG is the still fallback.
- The PNG has its own background, so it reads on a light or a dark page where the dark source is not available.

## For package registries

A registry page has no repository around it, so relative paths break or follow a moving branch. Before publishing, pin
them to the release tag:

```bash
brandforge readme-logo . --repo OWNER/NAME --tag v1.2.3                      # the pinned snippet
brandforge readme-logo . --repo OWNER/NAME --tag v1.2.3 --rewrite README.md  # the whole file, images pinned
```

Both print to stdout; put the result in the copy that is packaged. `--rewrite` changes relative `src`, `srcset` and
Markdown image targets, not links, and not fenced code. The URLs are
`https://raw.githubusercontent.com/OWNER/NAME/TAG/path`, so the tag must be pushed and the repository public.

## Checks

`readme-logo` exits 1 when one fails; `--check` also writes nothing and fails on a stale file.

| Check | Rule |
| --- | --- |
| Size | SVG at most 100 kB, PNG and GIF at most 200 kB (this tool's budgets); social card at most 1 MB (GitHub's limit) |
| Safety | no `<script>`, event handler, `foreignObject`, `@import` or external reference in an SVG |
| Fallback | the snippets' `<img>` is the PNG; the static banners exist and are current; the social card exists |
| Reduced motion | each animated SVG has a `prefers-reduced-motion` rule |
| Contrast | the text at 4.5:1 or more on `#FFFFFF`, `#0D1117` and the PNG plate. Mark colours are not checked here |

## What each place renders

Read and run on 2026-12-22. "Local render" means the place's published renderer code was run on a test README holding
the snippet. No page was published, so **nothing below was confirmed on a live page**.

| Place | `<source>` for dark | What a reader gets | Status |
| --- | --- | --- | --- |
| GitHub README | kept | light or dark SVG | markup confirmed by GitHub's Markdown API; live page unverified |
| PyPI | **removed** | the PNG (fallback) | local render with `readme_renderer` 46.0, `nh3` 0.3.8; live page unverified |
| crates.io | kept | light or dark SVG, following the site's theme switch | local render with `crates_io_markdown` at `902c2ab84e`; theme switch read in source; live page unverified |
| npm | kept by GitHub's Markdown API | unknown; the PNG if npm drops it | **unverified**: what npmjs.com does after that API is not published |
| GitHub social preview | n/a | the PNG card, uploaded by hand in repository settings | size rules from the docs; not uploaded |

### GitHub

- [Basic writing and formatting syntax](https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax):
  "The `<picture>` HTML element is supported"; use relative links for images in the repository.
- [Quickstart for writing on GitHub](https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/quickstart-for-writing-on-github):
  `<picture>` with `prefers-color-scheme` sources.
- [`POST /markdown`](https://docs.github.com/en/rest/markdown/markdown) with the snippet (mode `gfm`) returned both
  sources, wrapped in `<themed-picture>`. [github/markup](https://github.com/github/markup) is the published part of
  the pipeline; GitHub's sanitiser is not in it.
- Animation: [Working with non-code files](https://docs.github.com/en/repositories/working-with-files/using-files/working-with-non-code-files)
  says SVGs "don't currently support inline scripting or animation". That page is about viewing a file; whether an
  animated SVG moves inside a README is **unverified**.
- [Anonymized URLs](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/about-anonymized-urls):
  external images go through a caching proxy (camo).
- [Social media preview](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/customizing-your-repositorys-social-media-preview):
  PNG, JPG or GIF under 1 MB, 1280x640 for best display.

### PyPI

- [`readme_renderer/clean.py`](https://github.com/pypa/readme_renderer/blob/main/readme_renderer/clean.py): `picture`
  and `img` are allowed, `source` is not; `img` keeps `src`, `width`, `height`, `alt`, `align`, `class`. So the dark
  variant cannot be shown: **recorded fallback: the plated PNG**.
- Relative URLs pass through unchanged, so they would resolve against pypi.org: rewrite them.
- [`warehouse/filters.py`](https://github.com/pypi/warehouse/blob/main/warehouse/filters.py) (`camoify`) and
  [`csp.py`](https://github.com/pypi/warehouse/blob/main/warehouse/csp.py): images are served through PyPI's image
  proxy. A code search found no `prefers-color-scheme` in the site itself (only in its docs builds).

### crates.io

- [`crates_io_markdown/src/lib.rs`](https://github.com/rust-lang/crates.io/blob/main/crates/crates_io_markdown/src/lib.rs):
  adds `picture` and `source` with `media`, `srcset`. Relative URLs become `<repository>/raw/HEAD/...` (SVG with
  `?sanitize=true`), for GitHub, GitLab and Bitbucket only: not pinned to the release, so rewrite them.
- [`RenderedHtml.svelte`](https://github.com/rust-lang/crates.io/blob/main/svelte/src/lib/components/RenderedHtml.svelte):
  `prefers-color-scheme` sources follow the site's own theme setting.

### npm

- [About package README files](https://docs.npmjs.com/about-package-readme-files): rendered as GitHub Flavored
  Markdown through GitHub's API; the file updates only with a new version.
- [marky-markdown](https://github.com/npm/marky-markdown), the older published renderer, is archived; it says nothing
  about today's sanitiser, image proxy or theme.

### Raw files

A `HEAD` request for a tag-pinned SVG on `raw.githubusercontent.com` answered `content-type: image/svg+xml` with
`nosniff` (2026-12-22, observed, not a documented promise).

## Licences

The files in `readme-logo/` carry the brand's artwork licence. A repository that runs `reuse lint` adds
`<kit>/readme-logo/**` to the paths of that annotation; `REUSE.snippet.toml` does not list them yet.
