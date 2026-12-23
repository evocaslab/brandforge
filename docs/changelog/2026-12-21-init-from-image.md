# `init --from-image`

- `brandforge init <dir> --from-image logo.png [--name "Acme Labs"]` starts a kit from a raster logo: the dominant
  colours become roles (paper, surface, ink, muted, primary, accent, and on-primary), light and dark, and the pairs are
  proposed and adjusted until every one passes WCAG AA, so `brandforge check` passes at once.
- The masters are a draft. With `vtracer` or `potrace` on `PATH` the PNG is traced (a viewBox is added when the tool
  writes none; the circle-safe master is the trace scaled into the safe zone); without one a plain disc in the primary
  colour is written. Asset labels say "draft ... redraw" until a person redraws them.
- Conflicts with `--from`; refuses an existing kit without `--force`, and a file that is not a PNG.
