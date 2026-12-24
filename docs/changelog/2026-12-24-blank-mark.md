# `check` fails a blank mark or favicon

A mark or favicon master that drew nothing (empty, `fill-opacity="0"`, `display="none"`, off the canvas, a dot too
small to see) passed `brandforge check` with a "not judged" note. It is now the error `mark-contrast` ("it is blank"),
with or without a `paper` role. "Visible" means at least 4 opaque pixels' worth of paint when rendered at 32 px.

What to do on a finding: draw something in the master, inside its `viewBox`, at a size that survives 32 px.

An animated drawing (SMIL or `@keyframes`) whose still frame shows nothing is not failed; it keeps the note.
