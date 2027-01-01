# Why brandforge

An app needs colour tokens, light and dark logo variants, a favicon, icons and readable colour pairs. Files kept by
hand drift apart. `brandforge` builds them from one `brand.yaml` and a few master SVGs, one source file instead of
hand-made copies; a second `build` changes nothing, and `check` reports unreadable colour pairs, missing files and
stale output.

## In plain words

brandforge takes your logo drawings and colours and makes every icon, logo variant and colour file from them, then
checks the result.

Think of a print shop that keeps one original of your design. You ask for a badge, a poster or a shop sign, and each
is made from that original, so they all match. Before anything leaves the shop, someone checks that the lettering can
be read against its background. When you change the original, everything is made again from it. It is worth it when
your design appears in many places, and not when you need one picture once.

A small example, run in your project folder:

```bash
brandforge init .    # creates brand/brand.yaml (your colours and names) and sample SVG drawings
brandforge build .   # writes icons, light and dark logos and colour files to brand/generated/
brandforge check .   # reports unreadable colour pairs, missing files and out-of-date output
```

Where the picture of a print shop breaks:

- It does not design for you: the sample drawings are placeholders that you replace with your own.
- Passing `check` means the listed rules hold, such as contrast for the colour pairs you declared, not that the design
  is good.
- It does not deliver anything: your app or site still has to use the files in `brand/generated/`.

## When not to use it

- You need one favicon or one logo once. An export from your drawing tool is simpler.
- You only need to turn design tokens into code for many platforms. A token compiler does that better.
- You need something that designs the logo or judges how it looks. `brandforge` renders and checks declared rules.
- You need a stable command set. It is in development and may change between minor versions.

## Compared with

Checked on 2026-12-31.

| Alternative | Best at | Pick it instead when |
| --- | --- | --- |
| [brand.yml](https://github.com/posit-dev/brand-yml) | One `_brand.yml` that themes Quarto and Shiny, in Python and R | Your outputs are reports, dashboards and Shiny apps and you need a theme, not icons or checks |
| [brand-kit](https://github.com/rtorcato/brand-kit) | Banners, social cards and favicons for a repository, a review page, and `doctor` for drift; needs `rsvg-convert` for PNG | You want a repository's banners and social media images with almost no setup |
| [Style Dictionary](https://github.com/style-dictionary/style-dictionary) | Design tokens to CSS, iOS, Android and more | Tokens are the whole job and you target several platforms |
| [Terrazzo](https://github.com/terrazzoapp/terrazzo) | Code from W3C design tokens (DTCG) | Your team writes DTCG tokens by hand and needs only code |
| [@vite-pwa/assets-generator](https://github.com/vite-pwa/assets-generator) | PWA icons from one image | You build a PWA with Vite and need only its icons |
| [favicons](https://github.com/itgalaxy/favicons) | Favicons and their manifest files from Node.js | A Node.js build needs favicons and nothing else |

These can work after `brandforge`: it always writes DTCG tokens (`tokens.json`), which token compilers read, and it
can write a `_brand.yml` with `exports: [brand-yml]`.

Two parts are why `brandforge` exists: one static binary both builds the whole kit, PNG and ICO included, and checks it
in CI (contrast of declared pairs, missing forms, stale files). No tool above was found that does both for an app's
brand files.

## What stays out

`brandforge` does not design logos, judge looks, make artwork with AI or put the files into an app's templates, apart
from the copies you declare under `install:`.

## Sources

Opened on 2026-12-31:

- The READMEs of [brand.yml](https://github.com/posit-dev/brand-yml), [brand-kit](https://github.com/rtorcato/brand-kit),
  [Style Dictionary](https://github.com/style-dictionary/style-dictionary),
  [Terrazzo](https://github.com/terrazzoapp/terrazzo),
  [@vite-pwa/assets-generator](https://github.com/vite-pwa/assets-generator) and
  [favicons](https://github.com/itgalaxy/favicons).

The candidates came from web research and from GitHub repository searches for "brand kit generator cli svg favicon tokens contrast",
"brand assets from yaml cli" and "logo favicon icons generator from svg brand book cli". Only pages that were opened are
listed. Other tools may exist.
