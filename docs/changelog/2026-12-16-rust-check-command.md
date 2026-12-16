# Rust `check` command (R-2612152039-704d)

The Rust binary gained `brandforge check [--json] [--strict] <dir>`: every finding code of the Python command, with the
same messages, severities, order, text output, `--json` shape and exit codes (0 ok, 1 errors or strict warnings, 2 no
kit). About 80 scenarios on the sample kit are compared against the Python output (`tests/check_cases.py`). Known
differences: `font-unreadable` and library-worded `config-invalid` lines carry the Rust library's text, and where Python
stops with a traceback (a built kit whose mark master is not XML or has no viewBox) Rust reports `generated-unchecked`.
`svg-invalid` is worded the way Python's expat words it, for the mistakes the scenarios cover.
