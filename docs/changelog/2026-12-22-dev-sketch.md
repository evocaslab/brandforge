# `dev sketch` and the org must-have files

- `brandforge dev sketch <dir> <item> --letters EO --author Ana [--shape circle|square|rounded|hexagon]
  [--palette base,letters[,accent]]` writes three candidates (solid tile, outlined tile, tile with a bar) to
  `brand/dev/<item>/`, records them as variants of the `development:` item (a new `mark` item when there is none) and
  writes `sheet.html`, a contact sheet on light and dark at 128, 32 and 16 px. The letters are outlines of the Inter
  semibold subset compiled into the binary. Each file passes the SVG safety scan and the kit's `svg_bytes` budget.
- `report` now counts `banner.svg`, `banner-dark.svg` and `png/social-1280x640.png` among the must-have files of a
  `profile: org` kit.
