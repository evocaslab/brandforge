# feat/voice-and-vale: `voice:` in brand.yaml, a Voice section in the book, and the `vale` export

Request R-2611231422-0368, item B-261129-voice-and-vale (slice 2 of HQ `B-261123-brandkit-voice-and-exports`).

- `voice:` (schema 1 top level, schema 2 `identity.voice`; `migrate` moves it): `personality` (`is` / `not` per
  language), `do_dont` (`do` / `dont` per language), `banned` (per language code: `word`, optional `use`) and
  `spellings`. Texts need every language; no empty or space-padded text; a banned word repeated in one language
  (ignoring case) or a repeated spelling is a config error. Both JSON Schemas and the Rust model carry it.
- The book shows a "Voice rules" section when the block is present (banned words per shown language).
- Exporter `vale` (opt-in, Vale 3): `generated/vale/Brand/Banned.yml` (`substitution`), `Brand/BannedWords.yml`
  (`existence`), both `level: error` and `ignorecase: true`, and `config/vocabularies/Brand/accept.txt` with the
  spellings; regex characters are escaped, order is fixed. Listing `vale` without a `voice:` block is a config error.
  A test runs real Vale when it is installed.
- The sample kit has a short synthetic `voice:` block; it does not list `vale` under `exports:`, so the golden
  corpus gains no files (only the book and the brand.yaml copies change).
