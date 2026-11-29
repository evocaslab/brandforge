"""Terminal palette (B-261129-terminal-palette): terminal.json, nearest colours, terminal contrast, NO_COLOR."""

import json
from pathlib import Path

import pytest

from brandforge.build import build, plan
from brandforge.check import run_check
from brandforge.config import Brand, load_brand
from brandforge.contrast import ratio
from brandforge.terminal import (
    ANSI16,
    BACKGROUNDS,
    TERMINAL_FILE,
    ansi16_sgr,
    entry,
    nearest_ansi16,
    nearest_xterm256,
    terminal_rows,
    text_roles,
    xterm256,
)
from tests.conftest import edit_brand


def test_xterm256_values() -> None:
    assert xterm256(16) == "#000000"
    assert xterm256(196) == "#FF0000"
    assert xterm256(231) == "#FFFFFF"
    assert xterm256(232) == "#080808"
    assert xterm256(255) == "#EEEEEE"
    assert xterm256(9) == "#FF0000"  # 0-15: xterm's default ANSI values


@pytest.mark.parametrize(
    ("colour", "x256", "a16"),
    [("#FF0000", 196, 9), ("#808080", 244, 8), ("#000000", 16, 0), ("#ffffff", 231, 15), ("#5F87AF", 67, 12)],
)
def test_nearest_colours(colour: str, x256: int, a16: int) -> None:
    assert nearest_xterm256(colour) == x256
    assert nearest_ansi16(colour) == a16


def test_ansi16_sgr() -> None:
    assert [ansi16_sgr(i) for i in (0, 7, 8, 15)] == ["30", "37", "90", "97"]
    assert len(ANSI16) == 16


def test_entry_shapes() -> None:
    value = entry("#0f766e")
    assert value["truecolor"] == {"hex": "#0F766E", "fg": "38;2;15;118;110", "bg": "48;2;15;118;110"}
    x256 = value["xterm256"]
    assert isinstance(x256, dict)
    assert x256["fg"] == f"38;5;{x256['index']}"


def test_build_writes_terminal_json_deterministically(kit: Path, brand: Brand) -> None:
    first = plan(kit, brand).texts[TERMINAL_FILE]
    assert first == plan(kit, brand).texts[TERMINAL_FILE]
    document = json.loads(first)
    assert document["no_color"]["env"] == "NO_COLOR"
    assert document["no_color"]["url"] == "https://no-color.org"
    assert document["backgrounds"] == BACKGROUNDS
    assert document["text_roles"] == text_roles(brand)
    assert list(document["roles"]) == list(brand.roles)
    for role in document["roles"].values():
        assert set(role) == {"light", "dark"}
    build(kit, brand, resvg_finder=lambda: None)
    assert (kit / TERMINAL_FILE).read_text(encoding="utf-8") == first
    again = build(kit, brand, resvg_finder=lambda: None)
    assert TERMINAL_FILE in again.unchanged
    assert not again.written


def test_sample_kit_passes_terminal_contrast(kit: Path, brand: Brand) -> None:
    rows = terminal_rows(brand)
    assert {row.fg for row in rows} == set(text_roles(brand))
    assert all(row.passes_declared for row in rows), rows
    report = run_check(kit)
    assert not [f for f in report.findings if f.code == "terminal-contrast"]
    assert [row for row in report.contrast if row.bg.endswith(" terminal")] == rows


def test_role_unreadable_on_both_terminals_fails(kit: Path) -> None:
    grey = "#777777"
    assert all(ratio(grey, bg) < 4.5 for bg in BACKGROUNDS.values())
    edit_brand(kit, 'muted:      {light: "#4B5F5A"', f'muted:      {{light: "{grey}"')
    report = run_check(kit)
    found = [f for f in report.findings if f.code == "terminal-contrast"]
    assert len(found) == 1
    assert found[0].severity == "error"
    assert found[0].where == "roles.muted"
    assert "#777777" in found[0].message
    assert "on dark #1E1E1E" in found[0].message
    assert "on light #FFFFFF" in found[0].message
    assert report.exit_code() == 1


def test_non_text_roles_are_not_checked(kit: Path) -> None:
    edit_brand(kit, 'focus:      {light: "#1D4ED8"', 'focus:      {light: "#777777"')
    brand = load_brand(kit)
    assert "focus" not in text_roles(brand)
    assert all(row.fg != "focus" for row in terminal_rows(brand))
