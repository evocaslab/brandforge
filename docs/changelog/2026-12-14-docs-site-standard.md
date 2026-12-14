# docs/site-standard: the docs page passes the HQ docs-site checklist

Request R-2612101552-7ebf.

- The page (`docs/site/`) now has install ways, a first run with real output, tasks, a reference (commands, exit codes,
  checks, outputs, configuration), header navigation with a link to the docs root, and a footer.
- Added `404.html`, `llms.txt`, `sitemap.xml`, the favicon link on every page and Open Graph tags; `pages.yml` also
  copies the social card as `og.png`.
- The CSP no longer allows scripts, fonts or connections: the page has none.
- `tests/test_docs_site.py` pins the required files, that nothing loads from elsewhere, the anchors, and that every
  output line on the page is one the CLI prints.
