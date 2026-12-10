# feat/kit-quality: lockup text as paths, upgrade notes, the `dark-look` warning, real-tool tests in CI

Request R-2612101908-2242; the CI part closes B-261129-exports-real-tool-check (R-2611231422-0368).

- The `<text>` of a lockup master is drawn as paths from the kit's font into `generated/<id>.svg`. Without a font file,
  a glyph or a supported text layout, `<text>` stays and `check` warns.
- `generated/manifest.json` records the brandforge version; a `build` after an upgrade lists the new files.
- `check` warns `dark-look` when the mark's background tile turns from dark to light (or back) in the dark variant;
  `assets[].accept_dark_look: true` accepts it.
- CI (`check.yml`, `nightly.yml`) installs Vale 3.30.0 (sha256 checked) and `@google/design.md` 0.4.0 (npm lockfile;
  0.4.1 was never published) and sets `BRANDFORGE_REQUIRE_TOOLS`, so their tests fail instead of skipping. Both pass,
  with a Cyrillic banned word too, and the README warning about it is gone.
- Not in the Rust port: outlining lockup text and the `lockup-*` and `dark-look` warnings.
