#!/usr/bin/env bash
# Check the layer rules of ARCHITECTURE.md over src/brandforge/ (text matching, no build, no network).
#
# Usage: scripts/boundaries.sh
#
#   domain   the domain modules (model, assets, contrast, SVG, tokens, fonts, text) import only other domain modules
#   cli      only cli.py imports typer, and no module imports cli.py (it is the top layer)
#   network  no module imports a network library: the tool uses no network at run time
#   check    check.py writes no file (`check` is pure)
#
# One line per problem, then exit 1; prints "ok: ..." and exits 0 when clean. Run by `dossier check` (boundaries)
# and `just q-boundaries` (part of `just q-check`).
set -euo pipefail

cd "$(dirname "$0")/../src/brandforge"
problems=0

problem() {
    echo "$1"
    problems=$((problems + 1))
}

# The domain layer: pure functions of the parsed Brand model and their helpers.
domain=" config config2 inherit profiles schema schema_gen assets contrast cvd svgtools animation scope tokens fonts booktext preview_text legal jsonout terminal "

for module in ${domain}; do
    [[ -f "${module}.py" ]] || continue
    # Relative imports, at any indent: `from .x import ...` and `from . import x, y`.
    for dep in $(grep -hoE '^[[:space:]]*from \.[a-z_0-9]+' "${module}.py" | sed -E 's/.*from \.//' || true) \
        $(grep -hoE '^[[:space:]]*from \. import [a-z_0-9, ]+' "${module}.py" | sed -E 's/.*import //; s/,/ /g' || true); do
        case "${domain}" in
            *" ${dep} "*) ;;
            *) problem "domain: ${module}.py imports ${dep} (a command module)" ;;
        esac
    done
done

if hits="$(grep -lE '^[[:space:]]*(import typer|from typer)' -- *.py | grep -vx 'cli.py')"; then
    while IFS= read -r file; do problem "cli: ${file} imports typer (only cli.py may)"; done <<<"${hits}"
fi
if hits="$(grep -nE '^[[:space:]]*from \.cli |^[[:space:]]*from \. import .*\bcli\b' -- *.py)"; then
    while IFS= read -r line; do problem "cli: ${line}"; done <<<"${hits}"
fi

network='(urllib|http|socket|ssl|requests|httpx|aiohttp|ftplib|smtplib|websockets?)'
if hits="$(grep -nE "^[[:space:]]*(import|from) ${network}([. ]|$)" -- *.py)"; then
    while IFS= read -r line; do problem "network: ${line}"; done <<<"${hits}"
fi

if hits="$(grep -nE 'write_text|write_bytes|\bopen\(|shutil\.(copy|move)|\.mkdir\(|\.unlink\(' check.py)"; then
    while IFS= read -r line; do problem "check: check.py:${line}"; done <<<"${hits}"
fi

if [[ "${problems}" -gt 0 ]]; then
    echo "${problems} boundary problem(s)" >&2
    exit 1
fi
echo "ok: domain modules import only the domain, only cli.py uses typer, no network, check.py writes nothing"
