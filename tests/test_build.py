import json
import struct
from pathlib import Path

import pytest

from brandforge.build import BuildError, RasterJob, build, find_resvg, make_ico, png_size, render_png
from brandforge.config import Brand, load_brand
from tests.conftest import edit_brand, make_png
from tests.dtcg import validate


def snapshot(kit: Path) -> dict[str, bytes]:
    return {
        p.relative_to(kit).as_posix(): p.read_bytes()
        for p in sorted((kit / "generated").rglob("*"))
        if p.is_file()
    }


def test_build_without_resvg_writes_text_files_and_says_why(kit: Path, brand: Brand) -> None:
    report = build(kit, brand, resvg_finder=lambda: None)
    assert report.png_skipped is not None
    assert "resvg" in report.png_skipped
    files = snapshot(kit)
    assert {
        "generated/tokens.css",
        "generated/tokens.json",
        "generated/favicon.svg",
        "generated/manifest.json",
    } <= set(files)
    assert not any(name.endswith((".png", ".ico")) for name in files)


def test_second_run_changes_nothing(kit: Path, brand: Brand, fake_resvg: Path) -> None:
    finder = lambda: str(fake_resvg)  # noqa: E731
    first = build(kit, brand, resvg_finder=finder)
    before = snapshot(kit)
    mtimes = {name: (kit / name).stat().st_mtime_ns for name in before}
    second = build(kit, brand, resvg_finder=finder)
    assert first.written
    assert second.written == []
    assert second.removed == []
    assert sorted(second.unchanged) == sorted(before)
    assert snapshot(kit) == before
    assert {name: (kit / name).stat().st_mtime_ns for name in before} == mtimes


def test_second_run_changes_nothing_without_resvg(kit: Path, brand: Brand) -> None:
    build(kit, brand, resvg_finder=lambda: None)
    before = snapshot(kit)
    second = build(kit, brand, resvg_finder=lambda: None)
    assert second.written == []
    assert snapshot(kit) == before


def test_build_with_resvg_makes_png_and_ico(kit: Path, brand: Brand, fake_resvg: Path) -> None:
    report = build(kit, brand, resvg_finder=lambda: str(fake_resvg))
    assert report.png_skipped is None
    assert png_size((kit / "generated/png/icon-512.png").read_bytes()) == (512, 512)
    assert png_size((kit / "generated/png/apple-touch-icon.png").read_bytes()) == (180, 180)
    ico = (kit / "generated/favicon.ico").read_bytes()
    reserved, kind, count = struct.unpack("<HHH", ico[:6])
    assert (reserved, kind) == (0, 1)
    assert count == 3


def test_check_mode_lists_stale_files_and_writes_nothing(kit: Path, brand: Brand) -> None:
    dry = build(kit, brand, dry=True, resvg_finder=lambda: None)
    assert "generated/tokens.css" in dry.stale
    assert not (kit / "generated").exists()
    build(kit, brand, resvg_finder=lambda: None)
    assert build(kit, brand, dry=True, resvg_finder=lambda: None).stale == []


def test_edit_regenerates_only_what_changed_and_removes_stale(kit: Path, fake_resvg: Path) -> None:
    finder = lambda: str(fake_resvg)  # noqa: E731
    build(kit, load_brand(kit), resvg_finder=finder)
    leftover = kit / "generated/old-file.txt"
    leftover.write_text("x", encoding="utf-8")
    edit_brand(kit, 'danger:     {light: "#B91C1C"', 'danger:     {light: "#B91C1D"')
    report = build(kit, load_brand(kit), resvg_finder=finder)
    assert "generated/tokens.css" in report.written
    assert "generated/tokens.json" in report.written
    assert "generated/mark-dark.svg" in report.unchanged
    assert "generated/old-file.txt" in report.removed
    assert not leftover.exists()


def test_tokens_css_has_both_theme_mechanisms(kit: Path, brand: Brand) -> None:
    build(kit, brand, resvg_finder=lambda: None)
    css = (kit / "generated/tokens.css").read_text(encoding="utf-8")
    assert ':root[data-theme="dark"]' in css
    assert "@media (prefers-color-scheme: dark)" in css
    assert ':root:not([data-theme="light"])' in css
    assert "--color-primary: #0F766E;" in css


def test_tokens_json_has_both_themes(kit: Path, brand: Brand) -> None:
    build(kit, brand, resvg_finder=lambda: None)
    document = json.loads((kit / "generated/tokens.json").read_text(encoding="utf-8"))
    assert document["color"]["light"]["primary"]["$value"]["hex"] == "#0F766E"
    assert document["color"]["dark"]["primary"]["$value"]["hex"] == "#5EEAD4"
    assert document["color"]["light"]["primary"]["$value"]["components"][0] == pytest.approx(
        15 / 255, abs=1e-6
    )
    assert validate(document) == []


def test_validator_rejects_the_old_shapes() -> None:
    assert validate({"color": {"a": {"$type": "color", "$value": "#0F766E"}}})
    assert validate({"radius": {"sm": {"$value": "4px"}}})
    assert validate({"fonts": {"sans": {"family": "Inter", "files": []}}})


def test_variants_are_remapped_and_mono_uses_current_colour(kit: Path, brand: Brand) -> None:
    build(kit, brand, resvg_finder=lambda: None)
    dark = (kit / "generated/mark-dark.svg").read_text(encoding="utf-8")
    mono = (kit / "generated/mark-mono.svg").read_text(encoding="utf-8")
    assert "#0F766E" not in dark.upper()
    assert "#5EEAD4" in dark.upper()
    assert "currentColor" in mono
    assert "#0F766E" not in mono.upper()


def test_favicon_adapts_to_dark_scheme(kit: Path, brand: Brand) -> None:
    build(kit, brand, resvg_finder=lambda: None)
    favicon = (kit / "generated/favicon.svg").read_text(encoding="utf-8")
    assert "prefers-color-scheme: dark" in favicon


def test_manifest_lists_generated_files(kit: Path, brand: Brand) -> None:
    build(kit, brand, resvg_finder=lambda: None)
    manifest = json.loads((kit / "generated/manifest.json").read_text(encoding="utf-8"))
    assert "generated/favicon.svg" in json.dumps(manifest)


def test_make_ico_rejects_non_png() -> None:
    with pytest.raises(BuildError):
        make_ico([b"not a png"])


def test_make_ico_roundtrip() -> None:
    ico = make_ico([make_png(16, 16), make_png(32, 32)])
    assert struct.unpack("<HHH", ico[:6]) == (0, 1, 2)
    assert ico[6] == 16
    assert ico[22] == 32


def test_failing_resvg_is_a_build_error(tmp_path: Path) -> None:
    broken = tmp_path / "broken"
    broken.write_text("#!/bin/sh\necho boom >&2\nexit 3\n", encoding="utf-8")
    broken.chmod(0o755)
    with pytest.raises(BuildError, match="boom"):
        render_png(str(broken), RasterJob("generated/x.png", "<svg/>", 8, 8))


def test_resvg_env_override(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> None:
    monkeypatch.setenv("HOME", str(tmp_path))  # no ~/.cargo/bin/resvg from the machine
    monkeypatch.delenv("BRANDKIT_RESVG", raising=False)
    monkeypatch.setenv("BRANDFORGE_RESVG", "/opt/resvg")
    assert find_resvg() == "/opt/resvg"
    monkeypatch.delenv("BRANDFORGE_RESVG")
    monkeypatch.setenv("PATH", "")
    assert find_resvg() is None


def test_resvg_legacy_env_still_read_with_a_warning(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    monkeypatch.delenv("BRANDFORGE_RESVG", raising=False)
    monkeypatch.setenv("BRANDKIT_RESVG", "/opt/old-resvg")
    assert find_resvg() == "/opt/old-resvg"
    assert "BRANDKIT_RESVG is deprecated" in capsys.readouterr().err
    monkeypatch.setenv("BRANDFORGE_RESVG", "/opt/resvg")
    assert find_resvg() == "/opt/resvg"
