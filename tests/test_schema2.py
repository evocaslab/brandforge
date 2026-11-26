"""The `schema: 2` (grouped, pre-release) file shape: the tool reads it through the same internal model as schema 1."""

import shutil
from pathlib import Path

import pytest
from typer.testing import CliRunner

from evocaslab_brandkit.check import run_check
from evocaslab_brandkit.cli import app
from evocaslab_brandkit.config import BRAND_FILE, ConfigError, load_brand, parse_brand
from evocaslab_brandkit.scaffold import init_kit
from evocaslab_brandkit.schema import SCHEMA_FILE_2, load_schema, schema_problems
from evocaslab_brandkit.schema_gen import SCHEMA_DIALECT, render_schema

V2 = """\
schema: 2
languages:
  - {code: en, label: EN, name: English}
default_language: en
identity:
  name: {en: Example Co}
  tagline: {en: Plain tools.}
  mission: {en: Make tools.}
  vision: {en: No manuals.}
tokens:
  palette:
    teal-700: "#0F766E"
    teal-300: "#5EEAD4"
    white: "#FFFFFF"
    ink-900: "#10231F"
    ink-050: "#E6F0EE"
    night: "#0B1F1E"
  colour:
    paper: {light: "{palette.white}", dark: "{palette.night}", meaning: {en: Page background}}
    ink: {light: "{palette.ink-900}", dark: "{palette.ink-050}"}
    primary: {light: "{palette.teal-700}", dark: "{palette.teal-300}"}
    on-primary: {light: "{palette.white}", dark: "#0B1F1E"}
  type:
    families:
      sans: {family: Inter, fallback: [system-ui, sans-serif], license: OFL-1.1}
  custom:
    radius: {sm: 4px}
assets:
  - {id: mark, form: mark, path: masters/mark.svg}
  - {id: small-mark, form: small-mark, path: masters/small-mark.svg}
  - {id: circle-safe, form: circle-safe, path: masters/circle-safe.svg}
  - {id: still, form: still, path: masters/still.svg}
  - {id: maskable, form: maskable, path: masters/maskable.svg, mono: false}
outputs:
  app_icons: {background_role: paper}
checks:
  pairs:
    - {fg: ink, bg: paper, kind: text, level: aaa}
    - {fg: on-primary, bg: primary, kind: text, level: aa}
    - {fg: primary, bg: paper, kind: text, level: aa}
  budgets: {svg_bytes: 8192}
book:
  footer: true
"""


def _kit(tmp_path: Path, text: str = V2) -> Path:
    """A schema-2 kit: the sample's masters plus the given brand.yaml."""
    init_kit(tmp_path)
    kit = tmp_path / "brand"
    for extra in ("book", "masters/animated.svg"):
        target = kit / extra
        if target.is_dir():
            shutil.rmtree(target)
        else:
            target.unlink()
    (kit / BRAND_FILE).write_text(text, encoding="utf-8")
    return kit


def test_committed_schema_2_matches_the_model() -> None:
    committed = (Path(__file__).parent.parent / "src" / "evocaslab_brandkit" / SCHEMA_FILE_2).read_text(
        encoding="utf-8"
    )
    assert committed == render_schema(2), "run `uv run python -m evocaslab_brandkit.schema_gen`"
    assert load_schema(2)["$schema"] == SCHEMA_DIALECT


def test_aliases_resolve_and_groups_map_to_the_internal_model(tmp_path: Path) -> None:
    brand = load_brand(_kit(tmp_path))
    assert brand.roles["primary"].light == "#0F766E"
    assert brand.roles["primary"].dark == "#5EEAD4"
    assert brand.roles["on-primary"].dark == "#0B1F1E"
    assert brand.name == {"en": "Example Co"}
    assert brand.fonts["sans"].family == "Inter"
    assert brand.tokens == {"radius": {"sm": "4px"}}
    assert brand.icons.background_role == "paper"
    assert (brand.pairs[0].fg, brand.pairs[0].bg) == ("ink", "paper")


def test_check_and_build_read_schema_2(tmp_path: Path) -> None:
    kit = _kit(tmp_path)
    report = run_check(kit)
    assert [f.code for f in report.errors] == []
    assert CliRunner().invoke(app, ["build", str(tmp_path)]).exit_code == 0
    css = (kit / "generated" / "tokens.css").read_text(encoding="utf-8")
    assert "--color-primary: #0F766E" in css or "#0F766E" in css
    assert "--radius-sm: 4px" in css


def test_unknown_alias_is_named_with_its_path(tmp_path: Path) -> None:
    text = V2.replace('"{palette.teal-700}"', '"{palette.teal-999}"')
    with pytest.raises(ConfigError) as caught:
        parse_brand(text)
    assert caught.value.problems == [
        "tokens.colour.primary.light: unknown palette entry '{palette.teal-999}'",
    ]
    assert tmp_path.exists()


def test_shape_errors_cite_the_schema_2_file() -> None:
    document: dict[str, object] = {"schema": 2, "colours": {}}
    problems = schema_problems(document)
    assert problems
    assert all(f"schema {SCHEMA_FILE_2} #/" in p for p in problems)


def test_a_flat_file_is_not_a_schema_2_file() -> None:
    assert schema_problems({"schema": 2, "name": {"en": "x"}})


def test_model_rules_report_schema_2_paths() -> None:
    text = V2.replace("background_role: paper", "background_role: nope").replace(
        "{fg: ink, bg: paper,", "{fg: ink, bg: ghost,"
    )
    with pytest.raises(ConfigError) as caught:
        parse_brand(text)
    assert "outputs.app_icons.background_role: unknown role 'nope'" in caught.value.problems
    assert "checks.pairs: unknown role 'ghost'" in caught.value.problems


def test_language_keys_report_identity_paths() -> None:
    text = V2.replace("name: {en: Example Co}", "name: {en: Example Co, uk: X}")
    with pytest.raises(ConfigError) as caught:
        parse_brand(text)
    assert caught.value.problems[0].startswith("identity.name: keys ['en', 'uk'] must equal languages ['en']")


def test_schema_1_is_still_read(tmp_path: Path) -> None:
    init_kit(tmp_path)
    assert load_brand(tmp_path / "brand").schema_version == 1
