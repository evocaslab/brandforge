# Rust `book` command (R-2612152039-704d)

The Rust binary gained `brandforge book <dir> [--fragment FILE] [--out FILE] [--lang-attr A] [--theme-attr A]
[--folio DIR] [--id ID]`, with `preview` as the hidden alias. Output text, flags and exit codes follow the Python
command (0 ok, 1 unusable kit or master, 2 no kit or a bad attribute name or fragment id).

- The standalone page and the fragment are byte-identical to `tests/golden/sample-kit/generated/brand-book.html` and
  `brand-book-fragment.html`, and to Python's output on nine kits (digests in `tests/data/parity/book-render.json`).
- The page still loads nothing from the network.
- `--folio` writes the fragment pair and tokens CSS (and copies fonts that sit outside the page folder), identical to
  Python's files and notes.
- New modules: `preview` (the rest of the page renderer), `scope`, `devtab`, `folio`, `book_cmd`.
- Known approximation: a download's MIME type comes from a small extension table, not Python's `mimetypes`; a book
  section file that cannot be read is exit 1 (Python raises a traceback).
