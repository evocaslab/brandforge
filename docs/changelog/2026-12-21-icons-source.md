# `icons.source`: choose the master the app icons are rendered from

`png/apple-touch-icon.png`, `png/icon-192.png` and `png/icon-512.png` are rendered from the first `mark` asset. A kit
whose mark is a transparent (or animated) header mark and whose app icon is a separate master, drawn on its own opaque
rounded square, can now name that master:

```yaml
icons:                  # schema 2: outputs.app_icons
  background_role: paper
  source: app-icon      # an asset id
```

The three icons are rendered from that asset as drawn: an opaque master is not composed on the `background_role` colour
again, so the touch icon and icon-192/512 keep its own shape and colour. `check` reports an unknown asset id. Without
`source` nothing changes: the first `mark`, the touch icon on the background colour.
