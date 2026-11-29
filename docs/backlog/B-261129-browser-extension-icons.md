---
id: B-261129-browser-extension-icons
status: todo
requested: 2026-11-29
area: build
size: m
priority: 10
request: R-2611290254-8f2b
---

# Browser extension icon set from the brand file

Maintainer (R-2611290254-8f2b): use the app's branding in a new browser extension, "maybe you can also improve it for
brandforge" (now brandkit). Today brandkit builds favicons, PNG/ICO icons and a web `manifest.json`, but no icon set a
Chrome/Firefox (MV3) extension needs, so each extension hand-picks PNGs.

## Plan

1. A `extension` output: `icon-16.png`, `icon-32.png`, `icon-48.png`, `icon-128.png` from the emblem master (the
   128 px one with the store's 96 px art inside 16 px transparent padding), plus toolbar states: `action-*.png` in the
   brand colour and a grey `action-off-*.png` (the extension uses it when it is not connected or the page is not one it
   serves).
2. A `extension-icons.json` fragment with the `icons` and `action.default_icon` blocks to merge into a manifest (WXT
   reads `public/icon/*.png` by name: emit that layout too).
3. Contrast check of the 16 px icon on light and dark toolbars, in the existing contrast report.

## Done when

- `brandkit build` on the sample brand writes the four sizes and both action states; a test checks sizes and that the
  16 px icon passes the contrast check on both toolbar colours.
- The JSON fragment validates as the `icons` / `action` part of an MV3 manifest (test).
- README lists the new output.

## Not in scope

Store listing images (screenshots, promo tiles); animated icons.
