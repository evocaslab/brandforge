"""`check` warns when the dark variant turns the mark's background tile from dark to light."""

from pathlib import Path

import pytest

from brandforge.check import run_check
from brandforge.svgtools import parse, tile_fill
from tests.conftest import edit_brand

SVG = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">{}</svg>'
DOT = '<circle cx="32" cy="32" r="16" fill="#FFFFFF"/>'
TILE = SVG.format('<rect width="64" height="64" rx="14" fill="#0F766E"/>' + DOT)
ENTRY = "assets:\n  - {id: tile, form: mark, path: masters/tile.svg}\n"


def _add_tile(kit: Path, extra: str = "") -> None:
    (kit / "masters" / "tile.svg").write_text(TILE, encoding="utf-8")
    edit_brand(kit, "assets:\n", ENTRY.replace("}\n", f"{extra}}}\n"))


def _warnings(kit: Path) -> list[str]:
    return [finding.message for finding in run_check(kit).findings if finding.code == "dark-look"]


def test_a_tile_that_turns_light_is_warned(kit: Path) -> None:
    assert _warnings(kit) == []
    _add_tile(kit)
    [message] = _warnings(kit)
    assert "#0F766E" in message
    assert "#5EEAD4" in message
    assert "accept_dark_look: true" in message


@pytest.mark.parametrize(
    "extra",
    [", accept_dark_look: true", ", dark: false", ", colour_map: {'#0F766E': '#0F766E'}"],
)
def test_the_warning_can_be_accepted_or_avoided(kit: Path, extra: str) -> None:
    _add_tile(kit, extra)
    assert _warnings(kit) == []


@pytest.mark.parametrize(
    ("body", "expected"),
    [
        ('<rect width="64" height="64" fill="#0f766e"/>' + DOT, "#0F766E"),
        ('<g fill="#111"><circle cx="32" cy="32" r="30"/></g>' + DOT, "#111111"),
        ('<path style="fill: #222222" d="M0 0H64V64H0Z"/>' + DOT, "#222222"),
        ('<rect width="64" height="64" fill="#0F766E"/>', None),
        ('<rect width="20" height="64" fill="#0F766E"/>' + DOT, None),
        ('<rect width="64" height="64" fill="none"/>' + DOT, None),
    ],
)
def test_the_tile_is_the_first_large_filled_shape_with_something_on_it(
    body: str, expected: str | None
) -> None:
    assert tile_fill(parse(SVG.format(body))) == expected
