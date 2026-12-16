# Rust `report` command (R-2612152039-704d)

The Rust binary gained `brandforge report <registry> [--repos-root DIR] [--json]`. Its error and warning counts come from
the Rust `check`; text and JSON match the Python output on the parity registry.
