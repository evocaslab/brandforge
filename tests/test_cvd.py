from pathlib import Path

import pytest

from evocaslab_brandkit.check import run_check
from evocaslab_brandkit.config import ConfigError, load_brand
from evocaslab_brandkit.cvd import SIMULATIONS, cvd_rows, delta_e, delta_e2000, groups_of, simulate
from evocaslab_brandkit.preview import render_preview
from tests.conftest import edit_brand


@pytest.mark.parametrize(
    ("colour", "kind", "expected"),
    [
        ("#FF0000", "protanopia", "#6D5F00"),
        ("#00FF00", "protanopia", "#FFE500"),
        ("#0000FF", "protanopia", "#0059FF"),
        ("#FF0000", "deuteranopia", "#A39000"),
        ("#00FF00", "deuteranopia", "#EFD63A"),
        ("#FF0000", "tritanopia", "#FF000F"),
        ("#0000FF", "tritanopia", "#006B96"),
    ],
)
def test_simulation_of_pure_colours(colour: str, kind: str, expected: str) -> None:
    assert simulate(colour, kind) == expected


@pytest.mark.parametrize("kind", SIMULATIONS)
def test_greys_and_extremes_are_unchanged(kind: str) -> None:
    for grey in ("#000000", "#FFFFFF", "#808080"):
        got = simulate(grey, kind)
        assert all(abs(int(got[i : i + 2], 16) - int(grey[i : i + 2], 16)) <= 1 for i in (1, 3, 5))


def test_ciede2000_reference_pairs() -> None:
    # Sharma, Wu & Dalal (2005), supplementary test data, pairs 1 and 2.
    assert delta_e2000((50.0, 2.6772, -79.7751), (50.0, 0.0, -82.7485)) == pytest.approx(2.0425, abs=1e-4)
    assert delta_e2000((50.0, 3.1571, -77.2803), (50.0, 0.0, -82.7485)) == pytest.approx(2.8615, abs=1e-4)
    assert delta_e("#336699", "#336699") == 0


def test_sample_palette_passes(kit: Path) -> None:
    brand = load_brand(kit)
    assert groups_of(brand) == [["danger", "primary"]]
    assert all(row.passes for row in cvd_rows(brand))
    assert "cvd-indistinct" not in {f.code for f in run_check(kit).findings}


def test_indistinct_roles_are_a_warning_per_simulation_and_theme(kit: Path) -> None:
    edit_brand(
        kit,
        'primary:    {light: "#0F766E", dark: "#5EEAD4"',
        'primary:    {light: "#B91C1D", dark: "#FCA5A6"',
    )
    report = run_check(kit)
    findings = [f for f in report.findings if f.code == "cvd-indistinct"]
    assert len(findings) == 6  # 3 simulations x 2 themes
    assert {f.severity for f in findings} == {"warning"}
    assert any("dark, tritanopia" in f.message for f in findings)
    assert report.exit_code(strict=True) == 1


def test_custom_groups_and_threshold(kit: Path) -> None:
    edit_brand(kit, "budgets:", "cvd:\n  groups: [[primary, accent, danger]]\n  min_delta_e: 60\n\nbudgets:")
    brand = load_brand(kit)
    assert groups_of(brand) == [["primary", "accent", "danger"]]
    assert len(cvd_rows(brand)) == 3 * 2 * 3
    assert "cvd-indistinct" in {f.code for f in run_check(kit).findings}


def test_unknown_role_in_group_is_a_config_error(kit: Path) -> None:
    edit_brand(kit, "budgets:", "cvd:\n  groups: [[primary, nope]]\n\nbudgets:")
    with pytest.raises(ConfigError, match="nope"):
        load_brand(kit)


def test_preview_section_is_labelled_with_text(kit: Path) -> None:
    html = render_preview(kit, load_brand(kit))
    assert 'id="cvd"' in html
    assert "Protanopia" in html
    assert "Deuteranopia" in html
    assert "Tritanopia" in html
    assert 'data-mark="✓"' in html
