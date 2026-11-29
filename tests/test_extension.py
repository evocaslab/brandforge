"""Browser extension icons (B-261129-browser-extension-icons): sizes, action states, MV3 fragment, toolbar contrast."""

import json
import struct
from pathlib import Path
from typing import cast

from brandforge.build import build, plan
from brandforge.check import run_check
from brandforge.config import Brand, load_brand
from brandforge.contrast import ratio
from brandforge.extension import (
    ACTION_SIZES,
    EXT_DIR,
    FRAGMENT_FILE,
    ICON_SIZES,
    OFF_COLOUR,
    TOOLBARS,
    toolbar_rows,
)
from tests.conftest import edit_brand

PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"


def _expected(kit_dir: str) -> dict[str, int]:
    names = {f"icon-{size}.png": size for size in ICON_SIZES}
    names |= {f"action-{size}.png": size for size in ACTION_SIZES}
    names |= {f"action-off-{size}.png": size for size in ACTION_SIZES}
    flat = {f"{kit_dir}/{name}": size for name, size in names.items()}
    wxt = {f"{kit_dir}/wxt/icon/{name.removeprefix('icon-')}": size for name, size in names.items()}
    return flat | wxt


def test_build_writes_every_size_and_both_action_states(kit: Path, brand: Brand, fake_resvg: Path) -> None:
    report = build(kit, brand, resvg_finder=lambda: str(fake_resvg))
    expected = _expected(EXT_DIR)
    assert set(expected) <= set(report.written)
    for rel, size in expected.items():
        data = (kit / rel).read_bytes()
        assert data[:8] == PNG_SIGNATURE, rel
        assert struct.unpack(">II", data[16:24]) == (size, size), rel
    again = build(kit, brand, resvg_finder=lambda: str(fake_resvg))
    assert again.written == []


def test_action_states_differ_in_colour_only(kit: Path, brand: Brand) -> None:
    jobs = {job.path: job.svg for job in plan(kit, brand).rasters}
    on, off = jobs[f"{EXT_DIR}/action-16.png"], jobs[f"{EXT_DIR}/action-off-16.png"]
    assert "#0F766E" in on
    assert OFF_COLOUR in off
    assert "#0F766E" not in off
    assert on.replace("#0F766E", OFF_COLOUR) == off


def test_store_icon_keeps_transparent_padding(kit: Path, brand: Brand) -> None:
    svg = next(job.svg for job in plan(kit, brand).rasters if job.path == f"{EXT_DIR}/icon-128.png")
    assert '<rect x="16" y="16" width="96" height="96"' in svg


def _check_mv3_icons(document: dict[str, object]) -> list[str]:
    """The `icons` / `action` rules of the Chrome and Firefox MV3 manifest, as far as a fragment can show them."""
    problems: list[str] = []
    if set(document) != {"icons", "action"}:
        problems.append(f"keys {sorted(document)}")

    def icon_map(value: object, where: str) -> None:
        if not isinstance(value, dict) or not value:
            problems.append(f"{where}: not a non-empty object")
            return
        for key, path in cast("dict[object, object]", value).items():
            if not (isinstance(key, str) and key.isdigit() and int(key) > 0):
                problems.append(f"{where}: size key {key!r}")
            if not (isinstance(path, str) and path.endswith(".png") and not path.startswith(("/", "http"))):
                problems.append(f"{where}: path {path!r}")

    icon_map(document.get("icons"), "icons")
    action = document.get("action")
    if not isinstance(action, dict):
        problems.append("action: not an object")
        return problems
    block = cast("dict[str, object]", action)
    if set(block) != {"default_icon"}:
        problems.append("action: only default_icon expected")
    else:
        icon_map(block["default_icon"], "action.default_icon")
    return problems


def test_fragment_is_a_valid_mv3_icons_block(kit: Path, brand: Brand) -> None:
    text = plan(kit, brand).texts[FRAGMENT_FILE]
    document = json.loads(text)
    assert _check_mv3_icons(document) == []
    assert set(document["icons"]) == {str(size) for size in ICON_SIZES}
    assert "128" in document["icons"]  # the store needs it
    assert set(document["action"]["default_icon"]) == {str(size) for size in ACTION_SIZES}
    wxt = {f"{EXT_DIR}/wxt/{path}" for path in document["icons"].values()}
    wxt |= {f"{EXT_DIR}/wxt/{path}" for path in document["action"]["default_icon"].values()}
    assert wxt <= {job.path for job in plan(kit, brand).rasters}


def test_icon_16_passes_toolbar_contrast_on_light_and_dark(kit: Path, brand: Brand) -> None:
    rows = [row for row in toolbar_rows(kit, brand) if row.fg == "extension icon-16"]
    assert {row.theme for row in rows} == {"light", "dark"}
    assert all(row.passes_declared for row in rows), rows
    report = run_check(kit)
    assert [row for row in report.contrast if row.fg == "extension icon-16"] == rows
    assert not [f for f in report.findings if f.code == "extension-contrast"]


def test_off_icon_reads_on_its_plate_and_the_plate_on_the_dark_toolbar(brand: Brand) -> None:
    plate = brand.roles[brand.icons.background_role].light
    assert ratio(OFF_COLOUR, plate) >= 3
    assert ratio(plate, TOOLBARS["dark"]) >= 3


def test_low_contrast_plate_and_mark_warn(kit: Path) -> None:
    # A mid-grey plate and a mark near it fail on both toolbars.
    edit_brand(kit, 'paper:      {light: "#FFFFFF"', 'paper:      {light: "#7A7A7A"')
    for master in ("mark.svg", "small-mark.svg"):
        path = kit / "masters" / master
        path.write_text(
            path.read_text(encoding="utf-8").replace("#0F766E", "#808080").replace("#B45309", "#858585"),
            encoding="utf-8",
        )
    edit_brand(kit, 'primary:    {light: "#0F766E"', 'primary:    {light: "#808080"')
    found = [f for f in run_check(kit).findings if f.code == "extension-contrast"]
    assert found, "expected a toolbar contrast warning"
    assert all(f.severity == "warning" for f in found)


def test_no_mark_no_extension_output(kit: Path) -> None:
    edit_brand(kit, "form: mark,", "form: still,")
    brand = load_brand(kit)
    the_plan = plan(kit, brand)
    assert FRAGMENT_FILE not in the_plan.texts
    assert not [job for job in the_plan.rasters if job.path.startswith(EXT_DIR)]
    assert toolbar_rows(kit, brand) == []
