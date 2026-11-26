from pathlib import Path

import pytest
import yaml

from evocaslab_brandkit.check import run_check
from evocaslab_brandkit.config import BRAND_FILE, ConfigError, parse_brand
from evocaslab_brandkit.schema import SCHEMA_FILE, load_schema, schema_problems
from evocaslab_brandkit.schema_gen import SCHEMA_DIALECT, render_schema
from tests.conftest import edit_brand


def _document(kit: Path) -> dict[str, object]:
    return yaml.safe_load((kit / BRAND_FILE).read_text(encoding="utf-8"))


def test_committed_schema_matches_the_model() -> None:
    committed = (Path(__file__).parent.parent / "src" / "evocaslab_brandkit" / SCHEMA_FILE).read_text(
        encoding="utf-8"
    )
    assert committed == render_schema(), "run `uv run python -m evocaslab_brandkit.schema_gen`"


def test_schema_pins_draft_2020_12() -> None:
    assert load_schema()["$schema"] == SCHEMA_DIALECT


def test_valid_sample_passes(kit: Path) -> None:
    assert schema_problems(_document(kit)) == []
    assert not [f for f in run_check(kit).findings if f.code == "config-invalid"]


def test_wrong_hex_names_the_yaml_and_the_schema_path(kit: Path) -> None:
    edit_brand(kit, 'muted:      {light: "#4B5F5A"', 'muted:      {light: "#4B5F5"')
    report = run_check(kit)
    messages = [f.message for f in report.errors if f.code == "config-invalid"]
    assert len(messages) == 1
    assert messages[0].startswith("roles.muted.light: '#4B5F5' does not match")
    assert "schema brand.schema.json #/" in messages[0]
    assert "pattern" in messages[0]
    assert report.exit_code() == 1


def test_missing_languages_fails(kit: Path) -> None:
    document = _document(kit)
    del document["languages"]
    problems = schema_problems(document)
    assert problems == [f"brand.yaml: 'languages' is a required property (schema {SCHEMA_FILE} #/required)"]


def test_empty_languages_fails(kit: Path) -> None:
    document = _document(kit)
    document["languages"] = []
    (problem,) = schema_problems(document)
    assert problem.startswith("languages: [] should be non-empty")


def test_unknown_top_level_key_fails(kit: Path) -> None:
    document = _document(kit)
    document["colours"] = {}
    problems = schema_problems(document)
    assert len(problems) == 1
    assert "Additional properties are not allowed ('colours' was unexpected)" in problems[0]
    assert f"schema {SCHEMA_FILE} #/additionalProperties" in problems[0]


def test_schema_runs_before_the_model(kit: Path) -> None:
    """A shape error is reported by the schema alone, not mixed with the model's cross-field messages."""
    edit_brand(kit, "default_language: ", "default_language_typo: ")
    with pytest.raises(ConfigError) as caught:
        parse_brand((kit / BRAND_FILE).read_text(encoding="utf-8"))
    assert all("schema brand.schema.json" in problem for problem in caught.value.problems)


def test_optional_field_error_is_readable(kit: Path) -> None:
    edit_brand(kit, "path: masters/still.svg", "path: 42")
    problems = schema_problems(_document(kit))
    assert any(p.startswith("assets.") and ".path: 42 is not of type 'string'" in p for p in problems)
