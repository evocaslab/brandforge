"""Export formats (B-261129-exporters-interface): the registry contract, `exports:` in brand.yaml, `brandforge formats`."""

import json
import re
from pathlib import Path, PurePosixPath

import pytest
import yaml
from pydantic import ValidationError
from typer.testing import CliRunner

from brandforge import config, exporters
from brandforge.build import BuildError, plan
from brandforge.cli import app
from brandforge.config import BRAND_FILE, Brand, ConfigError, load_brand
from brandforge.exporters import REGISTRY, Exporter, dtcg
from brandforge.jsonout import JSON_SCHEMA_VERSION
from brandforge.migrate import migrate
from brandforge.schema_gen import generate_schema
from brandforge.tokens import JSON_HEADER
from tests.exporter_validators import VALIDATORS

runner = CliRunner()
SLUG = re.compile(r"^[a-z][a-z0-9-]*$")


def _append(kit: Path, text: str) -> None:
    path = kit / BRAND_FILE
    path.write_text(path.read_text(encoding="utf-8") + text, encoding="utf-8")


def _fake(name: str, files: dict[str, str], *, always_on: bool = False) -> Exporter:
    return Exporter(
        name=name,
        spec="Example spec",
        spec_version="1.0",
        url="https://example.com/spec",
        note="A test exporter.",
        outputs=tuple(files),
        always_on=always_on,
        render=lambda _brand: dict(files),
    )


def _inject(monkeypatch: pytest.MonkeyPatch, *extra: Exporter) -> None:
    """Swap in the shipped registry plus `extra` (the shipped one has no opt-in format to test with yet)."""
    registry = (*REGISTRY, *extra)
    monkeypatch.setattr(exporters, "REGISTRY", registry)
    monkeypatch.setattr(config, "EXPORT_NAMES", [e.name for e in registry])


def _no_schema_problems(_document: object) -> list[str]:
    """Skip the committed JSON Schema (its enum holds only the shipped names)."""
    return []


# region The contract every registered exporter passes


@pytest.mark.parametrize("exporter", REGISTRY, ids=[e.name for e in REGISTRY])
def test_exporter_contract(exporter: Exporter, brand: Brand) -> None:
    first = exporter.render(brand)
    assert first == exporter.render(brand), "render is deterministic"
    assert first, "an exporter writes at least one file for the sample kit"
    assert SLUG.match(exporter.name)
    assert exporter.spec
    assert exporter.spec_version
    assert exporter.note
    assert exporter.url.startswith("https://")
    for path in first:
        parts = PurePosixPath(path).parts
        assert parts[0] == config.GENERATED_DIR, path
        assert not PurePosixPath(path).is_absolute(), path
        assert ".." not in parts, path
        assert "\\" not in path, path
        assert path in exporter.outputs, path
    for text in first.values():
        assert text.endswith("\n")
    assert VALIDATORS[exporter.name](first) == []


def test_every_exporter_has_a_validator_and_a_unique_name() -> None:
    names = [e.name for e in REGISTRY]
    assert len(set(names)) == len(names)
    assert set(VALIDATORS) == set(names)
    assert names == config.EXPORT_NAMES


def test_dtcg_is_always_on_and_matches_the_tokens_header() -> None:
    entry = exporters.by_name("dtcg")
    assert entry.always_on
    assert entry.outputs == ("generated/tokens.json",)
    assert f"DTCG) {entry.spec_version}" in JSON_HEADER


def test_the_schemas_list_the_registry_names_as_an_enum() -> None:
    names = list(exporters.names())
    v1 = json.loads(json.dumps(generate_schema(1)))
    v2 = json.loads(json.dumps(generate_schema(2)))
    for prop in (v1["properties"]["exports"], v2["$defs"]["Outputs"]["properties"]["exports"]):
        assert prop["items"]["enum"] == names
        assert prop["uniqueItems"] is True


# endregion
# region `exports:` in brand.yaml


def test_no_key_empty_list_and_dtcg_build_the_same_bytes(kit: Path, brand: Brand) -> None:
    before = plan(kit, brand).texts
    _append(kit, "exports: []\n")
    assert plan(kit, load_brand(kit)).texts == before
    (kit / BRAND_FILE).write_text(
        (kit / BRAND_FILE).read_text(encoding="utf-8").replace("exports: []", "exports: [dtcg]"),
        encoding="utf-8",
    )
    listed = load_brand(kit)
    assert listed.exports == ["dtcg"]
    assert plan(kit, listed).texts == before


def test_unknown_format_is_a_config_error_naming_the_known_ones(kit: Path) -> None:
    _append(kit, "exports: [nope]\n")
    with pytest.raises(ConfigError) as caught:
        load_brand(kit)
    assert "exports.0" in str(caught.value)
    assert "'dtcg'" in str(caught.value)


def test_duplicate_format_is_a_config_error(kit: Path) -> None:
    _append(kit, "exports: [dtcg, dtcg]\n")
    with pytest.raises(ConfigError, match="non-unique"):
        load_brand(kit)


def test_the_model_names_unknown_and_duplicate_formats(brand: Brand) -> None:
    document = brand.model_dump(by_alias=True)
    with pytest.raises(ValidationError) as caught:
        Brand.model_validate({**document, "exports": ["nope", "dtcg", "dtcg"]})
    message = str(caught.value)
    known = ", ".join(sorted(config.EXPORT_NAMES))
    assert f"exports: unknown format 'nope' (known: {known}; see `brandforge formats`)" in message
    assert "exports: duplicate format" in message


def test_an_opt_in_format_is_written_only_when_listed(
    kit: Path, brand: Brand, monkeypatch: pytest.MonkeyPatch
) -> None:
    _inject(monkeypatch, _fake("fake", {"generated/fake.txt": "fake\n"}))
    assert "generated/fake.txt" not in plan(kit, brand).texts
    _append(kit, "exports: [fake]\n")
    # The committed schema has the shipped enum; the model reads the injected names.
    monkeypatch.setattr(config, "schema_problems", _no_schema_problems)
    texts = plan(kit, load_brand(kit)).texts
    assert texts["generated/fake.txt"] == "fake\n"
    manifest = json.loads(texts["generated/manifest.json"])
    assert "generated/fake.txt" in [entry["path"] for entry in manifest["files"]]
    assert list(texts)[:3] == ["generated/tokens.css", "generated/tokens.json", "generated/fake.txt"]


@pytest.mark.parametrize(
    ("files", "message"),
    [
        ({"generated/tokens.css": "x\n"}, "another output writes: generated/tokens.css"),
        ({"generated/manifest.json": "x\n"}, "generated/manifest.json"),
        ({"generated/png/icon-192.png": "x\n"}, "generated/png/icon-192.png"),
        ({"generated/tokens.json": "x\n"}, "also written by dtcg"),
        ({"brand.yaml": "x\n"}, "not a path under generated/"),
        ({"generated/../brand.yaml": "x\n"}, "not a path under generated/"),
    ],
)
def test_clashes_and_paths_outside_generated_are_build_errors(
    kit: Path, brand: Brand, monkeypatch: pytest.MonkeyPatch, files: dict[str, str], message: str
) -> None:
    _inject(monkeypatch, _fake("fake", files, always_on=True))
    with pytest.raises(BuildError, match=re.escape(message)):
        plan(kit, brand)


def test_undeclared_output_and_unregistered_name_are_build_errors(
    kit: Path, brand: Brand, monkeypatch: pytest.MonkeyPatch
) -> None:
    sneaky = Exporter(
        name="sneaky",
        spec="Example spec",
        spec_version="1.0",
        url="https://example.com/spec",
        note="Writes a file it did not declare.",
        outputs=("generated/declared.txt",),
        always_on=True,
        render=lambda _brand: {"generated/other.txt": "x\n"},
    )
    _inject(monkeypatch, sneaky)
    with pytest.raises(BuildError, match="not one of its declared outputs"):
        plan(kit, brand)
    monkeypatch.setattr(exporters, "REGISTRY", REGISTRY)
    with pytest.raises(BuildError, match="unknown export format 'ghost'"):
        plan(kit, brand.model_copy(update={"exports": ["ghost"]}))


# endregion
# region Schema 2 and migrate


def test_schema_2_reads_outputs_exports_and_migrate_carries_it(kit: Path) -> None:
    _append(kit, "exports: [dtcg]\n")
    result = migrate(kit)
    document = yaml.safe_load(result.new)
    assert document["outputs"]["exports"] == ["dtcg"]
    assert "exports" not in document
    assert load_brand(kit).exports == ["dtcg"]


def test_schema_2_unknown_format_names_the_schema_2_path(kit: Path) -> None:
    _ = migrate(kit)
    path = kit / BRAND_FILE
    path.write_text(
        path.read_text(encoding="utf-8").replace("outputs:\n", "outputs:\n  exports: [nope]\n"),
        encoding="utf-8",
    )
    with pytest.raises(ConfigError, match=r"outputs\.exports\.0"):
        load_brand(kit)


def test_schema_2_model_errors_report_outputs_exports(kit: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    _ = migrate(kit)
    path = kit / BRAND_FILE
    path.write_text(
        path.read_text(encoding="utf-8").replace("outputs:\n", "outputs:\n  exports: [nope]\n"),
        encoding="utf-8",
    )
    monkeypatch.setattr(config, "schema_problems", _no_schema_problems)
    with pytest.raises(ConfigError, match=r"outputs\.exports: unknown format 'nope'"):
        load_brand(kit)


# endregion
# region `brandforge formats`


def test_cli_formats_text_lists_dtcg() -> None:
    result = runner.invoke(app, ["formats"])
    assert result.exit_code == 0
    assert f"dtcg  always on  {dtcg.SPEC} {dtcg.SPEC_VERSION}" in result.stdout
    assert "outputs: generated/tokens.json" in result.stdout
    assert _summary() in result.stdout


def _summary() -> str:
    """The count line of `brandforge formats` for the registry in effect."""
    opt_in = sum(not e.always_on for e in exporters.REGISTRY)
    return f"{len(exporters.REGISTRY)} format(s), {opt_in} opt-in"


def test_cli_formats_json(monkeypatch: pytest.MonkeyPatch) -> None:
    _inject(monkeypatch, _fake("fake", {"generated/fake.txt": "fake\n"}))
    result = runner.invoke(app, ["formats", "--json"])
    assert result.exit_code == 0
    document = json.loads(result.stdout)
    assert document["schema_version"] == JSON_SCHEMA_VERSION
    rows = {row["name"]: row for row in document["formats"]}
    assert rows["dtcg"] == {
        "name": "dtcg",
        "spec": dtcg.SPEC,
        "spec_version": dtcg.SPEC_VERSION,
        "url": dtcg.URL,
        "always_on": True,
        "outputs": ["generated/tokens.json"],
        "note": dtcg.NOTE,
    }
    assert rows["fake"]["always_on"] is False
    text = runner.invoke(app, ["formats"]).stdout
    assert "fake  opt-in  Example spec 1.0" in text
    assert _summary() in text


# endregion
