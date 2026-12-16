# Rust `frames` and `agent-help` commands, `report` library (R-2612152039-704d)

The Rust binary gained `brandforge frames [--out D] [--count 2..60] <dir>` (one frame sheet per animation, written only
when the bytes change) and `brandforge agent-help`. Both are byte-identical to the Python output on the sample kit
(vectors in `tests/data/parity/`, made by `tests/cli_cases.py`).

`report` is ported as the library module `report` (registry reading, clone walk, web detection, profile must-haves,
stale and missing files, invalid kits, text and JSON output) but is not a command yet: the error and warning counts of
each kit come from `check`, which is not in Rust. The parity test feeds those counts from the Python vector; the
command is wired once `check` lands.
