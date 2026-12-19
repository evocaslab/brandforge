# Raster variants in the Explorations tab (B-261219-explorations-raster-variants)

A `development` variant's `path` may now be `.png`, `.jpg` or `.jpeg` as well as `.svg`, so a kit can show an original
drawing instead of naming its file in `text`. The brand book embeds it as a `data:` URI on the light and the dark tile,
with the variant's `label` as alt text. The bytes are copied as they are, metadata included.

`check` refuses a missing file, a path that leaves the kit, and (`dev-variant-not-raster`) a file whose first bytes are
not the format its name says; `book` refuses to embed the last two.
