# feat/book-dev-tab: an "In development" tab in the brand book

Request: R-2611241706-8a9b.

- `brand.yaml` takes an optional `development:` block: items (id, localized title, kind, status, variants, comments).
  A variant is an SVG path, a colour set or a text, with label, author and date; a comment has author, required date,
  a length-capped text (plain or per language) and an optional `reply_to`. A `chosen` item names the asset it became.
  The JSON schema covers it. Unquoted YAML dates are read as ISO strings.
- `check` fails on an unknown status or kind, a comment without a date, a chosen item without a target, duplicate ids,
  an unknown `pick` or `reply_to`, and a variant file that is missing, unsafe, not an SVG, or animated without a
  reduced-motion guard.
- `brandforge book` has a second tab, "In development": `role=tablist` with arrows, Home and End, `#dev` in the URL,
  a no-script fallback that shows both panels. Items are grouped by status with counts; variants sit side by side on
  light and dark; comments are threaded; chips filter by kind and status; titles and comments follow the language
  switch. Print shows only the Brand tab. `audience: client` hides the tab unless `book.show_development: true`.
  The fragment and a kit without `development:` are unchanged.
- `brandforge dev add-item|add-variant|comment|set-status`: edit only the block, keep its order and the rest of the
  file, and validate the whole file before writing.
- `examples/mentalang-development.yaml`: a sample block with the open Mentalang choices.
