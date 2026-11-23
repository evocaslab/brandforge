# feat-dtcg-tokens: `tokens.json` is valid DTCG 2025.10

Requests: R-2611231422-0368, R-2611232144-5785.

- Colours: `$value` is a colour object `{colorSpace: "srgb", components: [r, g, b], hex: "#RRGGBB"}` instead of a bare
  hex string (the pre-2025.10 shape).
- Custom `tokens:` values get a `$type`: `4px` and `1rem` are `dimension` (`{value, unit}`), `200ms` and `1s` are
  `duration`, a bare number is `number`. A value no DTCG type fits stays in `tokens.css` only.
- The `fonts` group holds `fontFamily` tokens; the file list and licence moved under
  `$extensions["dev.brandkit"]` (reverse-domain vendor key).
- `$description` names the spec version.
- `tokens.css` is byte-identical before and after. The file keeps its name `tokens.json`; a rename to
  `brand.tokens.json` is left to the name decision (`B-261123-brandkit-name-and-rust-port`).
- Test: `tests/dtcg.py` validates the sample kit's output against the DTCG shape rules.
