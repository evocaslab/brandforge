"""`brandkit migrate`: schema 1 to schema 2 (pre-release), with a fixture pair and the check-after-migrate proof."""

import json
from pathlib import Path

from typer.testing import CliRunner

from evocaslab_brandkit.build import build
from evocaslab_brandkit.check import run_check
from evocaslab_brandkit.cli import app
from evocaslab_brandkit.config import BRAND_FILE, load_brand, parse_brand
from evocaslab_brandkit.jsonout import JSON_SCHEMA_VERSION
from evocaslab_brandkit.migrate import migrate
from evocaslab_brandkit.scaffold import init_kit

DATA = Path(__file__).parent / "data" / "migrate"
runner = CliRunner()


def _kit_with(tmp_path: Path, text: str) -> Path:
    (tmp_path / BRAND_FILE).write_text(text, encoding="utf-8")
    return tmp_path


def test_fixture_pair(tmp_path: Path) -> None:
    old = (DATA / "schema-1.brand.yaml").read_text(encoding="utf-8")
    kit = _kit_with(tmp_path, old)
    result = migrate(kit)
    expected = (DATA / "schema-2.expected.brand.yaml").read_text(encoding="utf-8")
    assert result.new == expected
    assert (kit / BRAND_FILE).read_text(encoding="utf-8") == expected
    assert parse_brand(expected) == parse_brand(old)  # the same internal model


def test_dry_run_writes_nothing(tmp_path: Path) -> None:
    old = (DATA / "schema-1.brand.yaml").read_text(encoding="utf-8")
    kit = _kit_with(tmp_path, old)
    result = runner.invoke(app, ["migrate", str(kit), "--dry-run"])
    assert result.exit_code == 0
    assert "would become schema 2" in result.output
    assert "+schema: 2" in result.output
    assert (kit / BRAND_FILE).read_text(encoding="utf-8") == old


def test_json_output(tmp_path: Path) -> None:
    kit = _kit_with(tmp_path, (DATA / "schema-1.brand.yaml").read_text(encoding="utf-8"))
    result = runner.invoke(app, ["migrate", str(kit), "--dry-run", "--json"])
    document = json.loads(result.stdout)
    assert (document["from"], document["to"], document["dry_run"], document["written"]) == (1, 2, True, False)
    assert document["already_schema_2"] is False
    assert document["schema_version"] == JSON_SCHEMA_VERSION
    assert "+schema: 2" in document["diff"]


def test_a_schema_2_file_is_left_alone(tmp_path: Path) -> None:
    expected = (DATA / "schema-2.expected.brand.yaml").read_text(encoding="utf-8")
    kit = _kit_with(tmp_path, expected)
    result = runner.invoke(app, ["migrate", str(kit)])
    assert result.exit_code == 0
    assert "already schema 2" in result.output
    assert (kit / BRAND_FILE).read_text(encoding="utf-8") == expected


def test_an_invalid_file_is_not_migrated(tmp_path: Path) -> None:
    old = (DATA / "schema-1.brand.yaml").read_text(encoding="utf-8").replace('"#0F766E"', '"#0F766"', 1)
    kit = _kit_with(tmp_path, old)
    result = runner.invoke(app, ["migrate", str(kit)])
    assert result.exit_code == 1
    assert "fix it first" in result.output
    assert (kit / BRAND_FILE).read_text(encoding="utf-8") == old


def test_no_kit_is_a_usage_error(tmp_path: Path) -> None:
    assert runner.invoke(app, ["migrate", str(tmp_path)]).exit_code == 2


def test_sample_kit_checks_strict_before_and_after_migrate(tmp_path: Path, fake_resvg: Path) -> None:
    init_kit(tmp_path)
    kit = tmp_path / "brand"
    before = load_brand(kit)
    build(kit, before, resvg_finder=lambda: str(fake_resvg))
    assert run_check(kit).exit_code(strict=True) == 0
    assert runner.invoke(app, ["migrate", str(tmp_path)]).exit_code == 0
    assert "schema: 2" in (kit / BRAND_FILE).read_text(encoding="utf-8")
    assert load_brand(kit) == before
    report = run_check(kit)  # the build output is still current: schema 2 gives byte-identical files
    assert report.findings == []
    assert report.exit_code(strict=True) == 0
    assert runner.invoke(app, ["check", str(tmp_path), "--strict"]).exit_code == 0
