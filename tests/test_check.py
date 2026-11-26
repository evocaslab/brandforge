import json
import re
from pathlib import Path

from evocaslab_brandkit.build import build
from evocaslab_brandkit.check import Report, run_check
from evocaslab_brandkit.config import load_brand
from evocaslab_brandkit.svgtools import measure_extent, parse, path_points
from tests.conftest import edit_brand


def codes(report: Report) -> set[str]:
    return {finding.code for finding in report.findings}


def write(kit: Path, rel: str, text: str) -> None:
    (kit / rel).write_text(text, encoding="utf-8")


def read(kit: Path, rel: str) -> str:
    return (kit / rel).read_text(encoding="utf-8")


def test_fresh_sample_has_only_the_not_built_warning(kit: Path) -> None:
    report = run_check(kit)
    assert report.errors == []
    assert codes(report) == {"not-built"}
    assert report.exit_code() == 0
    assert report.exit_code(strict=True) == 1


def test_built_sample_is_clean(kit: Path, fake_resvg: Path) -> None:
    build(kit, load_brand(kit), resvg_finder=lambda: str(fake_resvg))
    report = run_check(kit)
    assert report.findings == []
    assert report.exit_code(strict=True) == 0


def test_low_contrast_pair_fails(kit: Path) -> None:
    edit_brand(kit, 'muted:      {light: "#4B5F5A"', 'muted:      {light: "#C0C8C6"')
    report = run_check(kit)
    assert "contrast-fail" in codes(report)
    assert report.exit_code() == 1


def test_missing_asset(kit: Path) -> None:
    (kit / "masters/still.svg").unlink()
    report = run_check(kit)
    assert "asset-missing" in codes(report)
    assert report.exit_code() == 1


def test_asset_path_cannot_leave_the_kit(kit: Path) -> None:
    edit_brand(kit, "path: masters/still.svg", "path: ../outside.svg")
    assert "asset-path" in codes(run_check(kit))


def test_not_svg(kit: Path) -> None:
    edit_brand(kit, "path: masters/still.svg", "path: masters/still.png")
    write(kit, "masters/still.png", "x")
    assert "asset-not-svg" in codes(run_check(kit))


def test_external_url_script_and_foreign_object(kit: Path) -> None:
    text = read(kit, "masters/mark.svg")
    bad = text.replace(
        "</svg>",
        '<image href="https://example.com/x.png"/><script>alert(1)</script><foreignObject/></svg>',
    )
    write(kit, "masters/mark.svg", bad)
    found = codes(run_check(kit))
    assert {"svg-external-url", "svg-script", "svg-foreign-object"} <= found


def test_size_budget(kit: Path) -> None:
    edit_brand(kit, "svg_bytes: 8192", "svg_bytes: 100")
    assert "svg-size" in codes(run_check(kit))


def test_invalid_xml_and_missing_viewbox(kit: Path) -> None:
    write(kit, "masters/mark.svg", "<svg><g></svg>")
    assert "svg-invalid" in codes(run_check(kit))
    write(
        kit, "masters/mark.svg", '<svg xmlns="http://www.w3.org/2000/svg"><rect width="1" height="1"/></svg>'
    )
    assert "svg-no-viewbox" in codes(run_check(kit))


def test_colour_not_in_roles_is_flagged(kit: Path) -> None:
    text = read(kit, "masters/mark.svg")
    write(kit, "masters/mark.svg", text.replace("#0F766E", "#123456", 1))
    assert "svg-colour-not-a-role" in codes(run_check(kit))


def test_hand_written_animation_without_reduced_motion_block(kit: Path) -> None:
    text = read(kit, "masters/animated.svg").replace(
        "<title>", "<style>#ring{animation:spin 1s infinite}@keyframes spin{to{opacity:0}}</style><title>", 1
    )
    write(kit, "masters/animated.svg", text)
    brand_text = read(kit, "brand.yaml")
    write(kit, "brand.yaml", re.sub(r"    animation:\n(?:      .*\n)+", "", brand_text))
    assert "reduced-motion-missing" in codes(run_check(kit))


def test_sample_animated_asset_is_guarded_and_valid(kit: Path) -> None:
    found = codes(run_check(kit))
    assert not found & {"reduced-motion-missing", "reduced-motion-unguarded", "animation-invalid"}


def test_animation_target_that_does_not_exist_is_an_error(kit: Path) -> None:
    edit_brand(kit, 'target: "#hub"', 'target: "#nope"')
    report = run_check(kit)
    assert "animation-invalid" in codes(report)


def test_safe_zone_failure_and_pass(kit: Path) -> None:
    # A hexagon whose corners reach r=30 of 32 is outside the 0.4 maskable radius (12.8 of 32).
    hexagon = (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">'
        '<rect width="64" height="64" fill="#0F766E"/>'
        '<path d="M32 2 L58 17 L58 47 L32 62 L6 47 L6 17 Z" fill="#FFFFFF"/></svg>'
    )
    write(kit, "masters/maskable.svg", hexagon)
    report = run_check(kit)
    assert "safe-zone-outside" in codes(report)
    assert report.exit_code() == 1
    ok = read(kit, "masters/circle-safe.svg")
    write(kit, "masters/maskable.svg", ok)
    assert "safe-zone-outside" not in codes(run_check(kit))


def test_safe_zone_unverified_for_transforms(kit: Path) -> None:
    svg = (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">'
        '<rect width="64" height="64" fill="#0F766E"/>'
        '<circle cx="32" cy="32" r="5" fill="#FFFFFF" transform="translate(40 0)"/></svg>'
    )
    write(kit, "masters/maskable.svg", svg)
    report = run_check(kit)
    assert "safe-zone-unverified" in codes(report)
    assert "safe-zone-outside" not in codes(report)


def test_config_error_becomes_a_finding(kit: Path) -> None:
    write(kit, "brand.yaml", "schema: 2\n")
    report = run_check(kit)
    assert codes(report) == {"config-invalid"}
    assert report.exit_code() == 1


def test_json_report_shape(kit: Path) -> None:
    document = json.loads(run_check(kit).to_json())
    assert document["ok"] is True
    assert document["errors"] == 0
    assert document["warnings"] == 1
    assert {row["theme"] for row in document["contrast"]} == {"light", "dark"}


def test_stale_generated_files_after_edit(kit: Path, fake_resvg: Path) -> None:
    build(kit, load_brand(kit), resvg_finder=lambda: str(fake_resvg))
    (kit / "generated/tokens.css").unlink()
    report = run_check(kit)
    stale = [f for f in report.findings if f.code == "generated-stale"]
    assert [f.where for f in stale] == ["generated/tokens.css"]
    assert report.exit_code() == 0
    assert report.exit_code(strict=True) == 1


def test_editing_brand_yaml_after_build_marks_outputs_stale(kit: Path) -> None:
    build(kit, load_brand(kit), resvg_finder=lambda: None)
    edit_brand(kit, 'danger:     {light: "#B91C1C"', 'danger:     {light: "#B91C1D"')
    stale = {f.where for f in run_check(kit).findings if f.code == "generated-stale"}
    assert {"generated/tokens.css", "generated/tokens.json"} <= stale


def test_path_geometry_arcs_and_curves() -> None:
    points = path_points("M0 0 H10 V10 L0 10 Z M20 20 C 25 20 30 25 30 30 A 5 5 0 0 1 20 30")
    assert (10.0, 0.0) in points
    assert (10.0, 10.0) in points
    assert len(points) > 10
    extent = measure_extent(
        parse(
            '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><circle cx="32" cy="32" r="10"/></svg>'
        )
    )
    assert extent is not None
