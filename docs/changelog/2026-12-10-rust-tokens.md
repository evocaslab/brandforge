# Rust port: `tokens.json` and `tokens.css`

- The Rust library writes both token files and the `@font-face` rules byte for byte as the Python tool does;
  `tests/data/parity/tokens.json` pins it. No command writes them yet (that comes with `build`).
