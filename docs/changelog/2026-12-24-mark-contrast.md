# `check` fails a mark or favicon that does not show on the kit's paper

`brandforge check` passed a mark at 1.02:1 on white and a favicon that drew a blank square. The toolbar contrast
calculation now also covers the mark and the favicon against the `paper` role, light and dark: a drawing passes when
at least one of its colours reaches 3:1, else the error `mark-contrast`. This is a house rule; WCAG exempts logos.

What to do when a kit now fails:

- the dark paper: give the asset a dark variant (`dark: true` with a `colour_map`, or `dark_path`), or draw it on a
  plate;
- the light paper: darken a colour of the mark or the small mark;
- the paper itself is unusual: set the `paper` role to what the mark really sits on.

A kit without a `paper` role gets the warning `mark-contrast-none` (an error under `--strict`).
