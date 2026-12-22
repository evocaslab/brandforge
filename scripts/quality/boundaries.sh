#!/usr/bin/env bash
# Layering rule of ARCHITECTURE.md (Modules): no module below the CLI imports it. Run by `dossier check` (boundaries).
# Usage: scripts/quality/boundaries.sh   (from the repo root; exit 1 names the files that break the rule)
set -euo pipefail

src=crates/brandforge/src
[[ -f "${src}/cli.rs" ]] || { echo "boundaries: ${src}/cli.rs not found" >&2; exit 2; }

# -z reads a whole file, so a grouped `use crate::{ .., cli, .. }` over several lines is found too.
status=0
found="$(grep -rlPz --include='*.rs' '\b(crate|super)::(\{[^;]*\b)?cli\b' "${src}")" || status=$?
case "${status}" in
  0) echo "boundaries: these import the CLI layer: ${found//$'\n'/ }" >&2; exit 1 ;;
  1) exit 0 ;;
  *) echo "boundaries: grep failed" >&2; exit 2 ;;
esac
