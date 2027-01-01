# Security scan record

`just q-ommascan` runs `ommascan scan static . --preset public` (rules, gitleaks history, zizmor, osv). It needs `ommascan`
on `PATH` and `OMMASCAN_RULES` set to the ommascan clone's `rules/` directory. Findings are fixed or recorded here, one by
one (R-2611240152-8d82, R-2611251011-4303).

## Last scan: 2027-01-01

No active finding. Four were open:

| Rule | Where | Severity | Handling |
| --- | --- | --- | --- |
| `rust-timing-unsafe-compare` | `crates/brandforge/src/raster.rs` | medium | Fixed: `starts_with` for the PNG signature, which is not a secret. |
| `rust-fs-dynamic-path` | `crates/brandforge/src/install.rs` | medium | False positive, suppressed on the line: `from` is checked by `plain` just before. |
| `rust-fs-dynamic-path` | `crates/brandforge/src/readme_logo.rs` | medium | False positive, suppressed on the line: the path parts are two constants. |
| `RUSTSEC-2024-0436` | `paste` 1.0.15 (`Cargo.lock`) | high | Accepted until 2027-03-31 (`ommascan.toml`): unmaintained, not a vulnerability; no fixed version. |

## 2026-11-26

No finding (R-2611261911-e5b4). Three were fixed in the code, none ignored:

| Rule | Where | Severity | Fix |
| --- | --- | --- | --- |
| `cache-poisoning` | `.github/workflows/release.yml` | high | `setup-uv` with `enable-cache: false`: the release build restores no cache another run could have written. |
| `unpinned-tools` | `.github/workflows/check.yml`, `release.yml` | medium | `setup-uv` pins `version: "0.13.8"`, `setup-just` pins `just-version: "1.59.0"`. |
| `agent-pipe-to-shell` | `needs.yaml` (`fix:` of the `uv` tool) | medium | The hint links the uv install page instead of piping the vendor's installer into a shell. |

## 2026-11-25

One finding, accepted then: `agent-pipe-to-shell` at `needs.yaml:20`, the vendor's installer piped into a shell as the
install hint for `uv`. Nothing executed it; it was replaced by a link on 2026-11-26.
