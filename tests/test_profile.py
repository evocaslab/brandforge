"""`profile:` in brand.yaml: must-haves per profile in `report`, `check --strict` for a CLI kit, both schemas."""

import json
from pathlib import Path

import pytest
from typer.testing import CliRunner

from brandforge.build import build
from brandforge.check import run_check
from brandforge.cli import app
from brandforge.config import BRAND_FILE, ConfigError, load_brand
from brandforge.migrate import migrate
from brandforge.profiles import MUST_HAVES
from brandforge.report import inspect_kit
from brandforge.scaffold import init_kit
from tests.conftest import edit_brand

runner = CliRunner()
MASKABLE = (
    "  - {id: maskable, form: maskable, path: masters/maskable.svg, mono: false, "
    "label: {en: Maskable app icon, uk: Іконка застосунку (maskable)}}\n"
)
REGISTRY = "repos:\n  - url: https://github.com/acme/tool.git\n    tags: [cli]\n"


def _cli_kit(project: Path) -> Path:
    """A sample kit with `profile: cli` and no maskable master."""
    init_kit(project)
    kit = project / "brand"
    edit_brand(kit, "schema: 1\n", "schema: 1\nprofile: cli\n")
    edit_brand(kit, MASKABLE, "")
    return kit


def test_default_profile_is_web(kit: Path) -> None:
    assert load_brand(kit).profile == "web"
    assert "profile" not in (kit / BRAND_FILE).read_text(encoding="utf-8")


def test_every_profile_has_must_haves() -> None:
    assert set(MUST_HAVES) == {"web", "cli", "library", "docs"}
    assert "maskable" in MUST_HAVES["web"].forms
    for profile in ("cli", "library"):
        assert "maskable" not in MUST_HAVES[profile].forms
        assert not any("maskable" in f or "apple-touch" in f for f in MUST_HAVES[profile].files)


def test_unknown_profile_is_refused(kit: Path) -> None:
    edit_brand(kit, "schema: 1\n", "schema: 1\nprofile: desktop\n")
    with pytest.raises(ConfigError):
        load_brand(kit)


def test_cli_kit_without_maskable_passes_strict_and_report(tmp_path: Path, fake_resvg: Path) -> None:
    project = tmp_path / "hq" / "repos" / "acme" / "tool"
    kit = _cli_kit(project)
    brand = load_brand(kit)
    assert brand.profile == "cli"
    build(kit, brand, resvg_finder=lambda: str(fake_resvg))
    assert run_check(kit).exit_code(strict=True) == 0
    assert runner.invoke(app, ["check", str(project), "--strict"]).exit_code == 0

    item = inspect_kit(kit, project)
    assert (item.profile, item.missing_forms, item.missing_files) == ("cli", [], [])
    assert item.status == "ok"

    registry = tmp_path / "hq" / "registry" / "shared"
    registry.mkdir(parents=True)
    (registry / "work.yaml").write_text(REGISTRY, encoding="utf-8")
    result = runner.invoke(app, ["report", str(registry.parent), "--json"])
    assert result.exit_code == 0, result.output
    kits = json.loads(result.output)["repos"][0]["kits"]
    assert kits[0]["profile"] == "cli"
    assert kits[0]["status"] == "ok"
    text = runner.invoke(app, ["report", str(registry.parent)]).output
    assert "acme/tool: ok (kit brand, profile cli, 0 errors, 0 warnings)" in text


def test_web_kit_without_maskable_is_reported(tmp_path: Path, fake_resvg: Path) -> None:
    init_kit(tmp_path)
    kit = tmp_path / "brand"
    edit_brand(kit, MASKABLE, "")
    build(kit, load_brand(kit), resvg_finder=lambda: str(fake_resvg))
    item = inspect_kit(kit, tmp_path)
    assert item.profile == "web"
    assert item.missing_forms == ["maskable"]
    assert item.missing_files == ["png/icon-maskable-512.png"]
    assert item.status == "warnings"


def test_invalid_kit_has_no_profile(kit: Path) -> None:
    edit_brand(kit, "schema: 1\n", "schema: 1\nprofile: desktop\n")
    item = inspect_kit(kit, kit.parent)
    assert (item.status, item.profile) == ("invalid", None)


def test_profile_survives_migrate_to_schema_2(tmp_path: Path) -> None:
    kit = _cli_kit(tmp_path)
    before = load_brand(kit)
    migration = migrate(kit)
    assert migration.written
    text = (kit / BRAND_FILE).read_text(encoding="utf-8")
    assert "schema: 2\nprofile: cli\n" in text
    assert load_brand(kit) == before
