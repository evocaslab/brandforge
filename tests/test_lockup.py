"""The text of a lockup master is drawn as paths from the kit's font."""

from pathlib import Path

import pytest

from brandforge.assets import records
from brandforge.build import build, plan
from brandforge.check import run_check
from brandforge.config import load_brand
from brandforge.lockup import outline
from brandforge.preview import render_preview
from tests.conftest import edit_brand, strip_sample_font

MASTER = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 64" aria-label="Example Co">'
    "<title>Example Co</title><style>@media (prefers-color-scheme: dark) { .t { fill: #E6F0EE; } }</style>"
    '<circle cx="32" cy="32" r="20" fill="#0F766E"/>'
    '<text x="64" y="40" fill="#10231F" class="t" font-family="Inter, sans-serif" font-size="24" '
    'font-weight="600">Example Co</text></svg>'
)
GENERATED = "generated/lockup.svg"
ENTRY = "assets:\n  - {id: lockup, form: lockup, path: masters/lockup.svg}\n"


def _add_lockup(kit: Path, svg: str = MASTER) -> None:
    (kit / "masters" / "lockup.svg").write_text(svg, encoding="utf-8")
    edit_brand(kit, "assets:\n", ENTRY)


def _codes(kit: Path) -> set[str]:
    return {finding.code for finding in run_check(kit).findings if finding.code.startswith("lockup-")}


def test_build_draws_the_name_as_paths_and_keeps_the_label(kit: Path) -> None:
    _add_lockup(kit)
    brand = load_brand(kit)
    record = next(item for item in records(brand) if item.id == "lockup")
    assert (record.path, record.generated) == (GENERATED, True)
    texts = plan(kit, brand).texts
    for rel in (GENERATED, "generated/lockup-dark.svg"):
        assert "<text" not in texts[rel]
        assert 'class="t" d="M' in texts[rel]
        assert 'role="img"' in texts[rel]
        assert 'aria-label="Example Co"' in texts[rel]
        assert texts[rel].count("<title>") == 1
    assert 'fill="#10231F"' in texts[GENERATED]
    _ = build(kit, brand, resvg_finder=lambda: None)
    assert build(kit, brand, resvg_finder=lambda: None).written == []
    assert "<text" not in render_preview(kit, brand).split("<body", 1)[1]
    assert _codes(kit) == set()


def test_a_kit_without_a_font_file_keeps_the_text_and_warns(kit: Path) -> None:
    _add_lockup(kit)
    strip_sample_font(kit)
    brand = load_brand(kit)
    assert next(item for item in records(brand) if item.id == "lockup").path == "masters/lockup.svg"
    assert GENERATED not in plan(kit, brand).texts
    assert _codes(kit) == {"lockup-no-font"}


def test_a_missing_glyph_keeps_the_text_and_warns(kit: Path) -> None:
    _add_lockup(kit, MASTER.replace(">Example Co</text>", ">Example 中</text>"))
    assert GENERATED not in plan(kit, load_brand(kit)).texts
    assert _codes(kit) == {"lockup-glyph-missing"}


def test_layout_it_cannot_draw_keeps_the_text_and_warns(kit: Path) -> None:
    _add_lockup(kit, MASTER.replace(">Example Co</text>", "><tspan>Example Co</tspan></text>"))
    assert _codes(kit) == {"lockup-text-unsupported"}


@pytest.mark.parametrize("selector", ["text.t", "text#name", "svg text:hover", "g > text[class]", "text .x"])
def test_a_css_rule_selecting_text_elements_keeps_the_text(kit: Path, selector: str) -> None:
    # A path would not match it, and the wordmark would lose its dark-mode colour.
    _add_lockup(kit, MASTER.replace(".t { fill", f"{selector}{{fill"))
    assert GENERATED not in plan(kit, load_brand(kit)).texts
    assert _codes(kit) == {"lockup-text-unsupported"}


def test_anchor_moves_the_path_and_an_unnamed_root_is_named(kit: Path) -> None:
    brand = load_brand(kit)
    svg = '<svg viewBox="0 0 99 20"><text x="50" y="15" font-size="10px" text-anchor="{}">A &amp; B</text></svg>'
    start = outline(kit, brand, svg.format("start")).svg
    middle = outline(kit, brand, svg.format("middle")).svg
    assert start != middle
    assert start.startswith(
        '<svg role="img" aria-label="A &amp; B" viewBox="0 0 99 20"><title>A &amp; B</title><path d='
    )
