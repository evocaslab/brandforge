# User stories

Who uses brandforge and what they need. Each story names the command that serves it. Names are synthetic.

## Developer of an app

- As a developer, I run `brandforge init .` so that my app gets a sample `brand/` kit to fill in.
- As a developer with an existing app, I run `brandforge init . --from <app>` so that the kit starts from my favicon,
  logo, manifest and colours, and I see what was guessed.
- As a developer, I run `brandforge build .` so that colour tokens (CSS and DTCG JSON), dark and one-colour SVGs, the
  favicon and PNG/ICO icons are generated and my app can import them.
- As a developer, I run `brandforge resolve favicon 32 dark` so that I know which file to show for a form, size and
  theme, including under reduced motion.
- As a developer, I use the Docker image so that the toolchain (resvg, locked dependencies) is the same on every
  machine.

## Maintainer or CI

- As a maintainer, I run `brandforge check . --strict` in CI so that a low contrast pair, a missing asset, an external
  URL in an SVG, an unguarded animation or a colour pair that is hard to tell apart fails the build.
- As a maintainer, I run `brandforge build . --check` so that a stale generated file is caught before merge.
- As a maintainer of many repos, I run `brandforge report <registry>` so that I see which repos have a kit, which
  must-have files are missing and which kits are stale, without changing anything.

## Designer or client

- As a designer, I open `brand-book.html` (`brandforge book .`) so that I review every asset on light and dark, at
  small sizes, with contrast ratios, typography and animations, in one file that works offline.
- As a designer, I record open choices in the `development:` block (`brandforge dev add-item`, `add-variant`,
  `comment`, `set-status`) so that candidates and their comments live in git and show in the "In development" tab.
- As a client, I read a book with `audience: client` so that I see the brand rules and downloads without developer
  sections or file paths.
- As a user with colour-vision deficiency or reduced-motion settings, I get a brand whose key colours stay
  distinguishable and whose animations show a still frame, because `check` enforces both.

## Embedding

- As a website owner, I build a book fragment (`brandforge book . --fragment F`) so that I embed the brand book in
  another page without style leaks.
