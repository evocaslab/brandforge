# folio fragments keep `unicode-range` and variable weights

- `book --folio` writes `unicode_range` for each font file that has a non-empty one; the note about overlapping subset
  files is gone.
- A weight range such as `"100 900"` is listed as that string (before, the font was left out). A weight outside 1 to
  1000 or a descending range is still left out, with a note.
- The folio fragment has no "Files" section and no table-of-contents entry for it; the brand book and `--fragment`
  keep it.
- A manifest with `unicode_range` needs a folio that reads the field; an older one refuses it.
