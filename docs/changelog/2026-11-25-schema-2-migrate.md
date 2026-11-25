# schema-2-migrate: `brandforge migrate` from schema 1 to schema 2

Request: R-2611240915-5553.

- `brandforge migrate <dir> [--dry-run] [--json]` rewrites a schema-1 `brand.yaml` as the grouped schema-2 shape
  (pre-release). The new text is parsed back and must give the same internal model as the old file before anything is
  written. A schema-2 file is left alone; an invalid file is refused (exit 1). Comments are not carried over and no
  palette is invented: role colours stay literals.
- Fixture pair: `tests/data/migrate/schema-1.brand.yaml` and `schema-2.expected.brand.yaml`.
- Test: the built sample kit passes `check --strict` before and after the migration, with byte-identical generated files.
- Golden: `tests/golden/sample-kit.schema-2.brand.yaml` is the sample kit's migrated file (`just q-golden-refresh`).
