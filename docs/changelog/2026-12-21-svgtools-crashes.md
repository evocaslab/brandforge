# SVG masters no longer end `check` or `build` in an error

- A path with a number after `Z` (`M0 0 Z 5 5`) is listed as unverified by the safe-zone check instead of failing it.
- Arc flags written without separators (`a1 1 0 011 1`, common in minified SVG) are read.
- A root `<svg/>` (also `<svg:svg>`) composes, and the dark style goes inside it; `<svg` inside a comment or an
  attribute value is no longer taken for the root.
- An SVG that declares an entity is reported as `svg-invalid`.
