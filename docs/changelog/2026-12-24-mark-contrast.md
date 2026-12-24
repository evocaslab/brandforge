# `check` fails a mark or favicon that does not show on the kit's paper

`brandforge check` passed a mark at 1.02:1 on white and a favicon that drew a blank square. The toolbar contrast
calculation now also covers the mark and the favicon against the `paper` role, light and dark, on their best colour.
Under 1.5:1 it is practically invisible: the error `mark-contrast`. From there to under 3:1 it is hard to see: a
warning of the same code, a failure under `--strict`. Both limits are house rules (WCAG exempts logos), set by what
was measured: the invisible mark was 1.02:1, while marks that look good measured 2.47:1 and 2.49:1.

What to do on a finding:

- the dark paper: give the asset a dark variant (`dark: true` with a `colour_map`, or `dark_path`), or draw it on a
  plate;
- the light paper: darken a colour of the mark or the small mark;
- the paper itself is unusual: set the `paper` role to what the mark really sits on.

A kit without a `paper` role gets the warning `mark-contrast-none` (an error under `--strict`).

Only what is really painted is judged (default black, named and `rgb()` colours included; masks, clip paths, unused
definitions and transparent shapes excluded). A drawing with a colour that cannot be resolved gets a "not judged"
note, which never fails. JSON readers: `severity` can now be `note`.
