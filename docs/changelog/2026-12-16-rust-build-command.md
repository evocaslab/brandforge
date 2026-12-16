# Rust `build` command (R-2612152039-704d)

The Rust binary gained `brandforge build [--check] <dir>`: tokens, SVG variants, favicons, manifest, PNG and ICO through
resvg 0.45.1. On the sample kit its output is byte-identical to the golden corpus, and a second build writes nothing.
