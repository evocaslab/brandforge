"""Vectors the Rust port is tested against (crates/brandforge/tests/), computed by the Python reference.

`tests/test_parity_vectors.py` fails when a committed file differs from what Python computes now, so the two
implementations cannot drift apart silently. Refresh after a deliberate change:
`uv run python -m tests.parity_vectors`.
"""

import json
from dataclasses import asdict
from pathlib import Path

from typer.testing import CliRunner

from brandforge.assets import records
from brandforge.cli import app
from brandforge.config import parse_brand
from brandforge.contrast import contrast_rows, ratio
from brandforge.cvd import SIMULATIONS, cvd_rows, delta_e, lab, simulate
from tests.animation_cases import animation_vectors
from tests.banner_cases import banner_vectors
from tests.book_cases import book_vectors, page_vectors, render_vectors
from tests.bootstrap_cases import bootstrap_vectors
from tests.build_cases import build_vectors
from tests.check_cases import check_vectors
from tests.cli_cases import cli_vectors
from tests.dev_cases import dev_vectors
from tests.export_cases import export_vectors, yaml_vectors
from tests.loader_cases import loader_vectors
from tests.svg_cases import svg_vectors
from tests.token_cases import token_vectors

ROOT = Path(__file__).parent.parent
SAMPLE = ROOT / "src" / "brandforge" / "templates" / "init" / "brand.yaml"
DATA = ROOT / "tests" / "data" / "parity"

# Black, white, primaries, near-threshold greys and a spread of hues.
COLOURS = (
    "#000000",
    "#FFFFFF",
    "#767676",
    "#777777",
    "#FF0000",
    "#00FF00",
    "#0000FF",
    "#FFFF00",
    "#0F766E",
    "#5EEAD4",
    "#B45309",
    "#7C3AED",
    "#10231F",
    "#E6F0EE",
    "#010203",
    "#fefdfc",
)


def _cli(*args: str) -> str:
    result = CliRunner().invoke(app, list(args))
    if result.exit_code != 0:
        raise RuntimeError(result.output)
    return result.output


def _colour_vectors() -> str:
    pairs = [(first, second) for first in COLOURS for second in COLOURS]
    document = {
        "colours": [
            {"hex": c, "lab": lab(c), "simulated": {kind: simulate(c, kind) for kind in SIMULATIONS}}
            for c in COLOURS
        ],
        "pairs": [
            {"first": a, "second": b, "ratio": ratio(a, b), "delta_e": delta_e(a, b)} for a, b in pairs
        ],
    }
    return json.dumps(document, indent=1) + "\n"


def _sample_rows() -> str:
    brand = parse_brand(SAMPLE.read_text(encoding="utf-8"), SAMPLE)
    document = {
        "records": [asdict(record) for record in records(brand)],
        "contrast": [asdict(row) for row in contrast_rows(brand)],
        "cvd": [{**asdict(row), "passes": row.passes} for row in cvd_rows(brand, with_normal=True)],
    }
    return json.dumps(document, indent=1) + "\n"


def render() -> dict[str, str]:
    """File name under tests/data/parity/ -> text."""
    return {
        "animation.json": animation_vectors(),
        **banner_vectors(),
        "book.json": book_vectors(),
        "book-render.json": render_vectors(),
        **page_vectors(),
        **build_vectors(),
        **check_vectors(),
        **cli_vectors(),
        "bootstrap.json": bootstrap_vectors(),
        "colour.json": _colour_vectors(),
        "dev.json": dev_vectors(),
        "export.json": export_vectors(),
        "formats.json": _cli("formats", "--json"),
        "formats.txt": _cli("formats"),
        "loader.json": loader_vectors(),
        "sample-rows.json": _sample_rows(),
        "svg.json": svg_vectors(),
        "tokens.json": token_vectors(),
        "yaml.json": yaml_vectors(),
    }


def main() -> None:
    DATA.mkdir(parents=True, exist_ok=True)
    for name, text in render().items():
        _ = (DATA / name).write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
