"""`brandkit report` and `brandkit init --from`, on synthetic registries and apps."""

import json
import re
from pathlib import Path

from typer.testing import CliRunner

from evocaslab_brandkit.bootstrap import darken, lighten
from evocaslab_brandkit.cli import app
from evocaslab_brandkit.config import load_brand, parse_brand
from evocaslab_brandkit.jsonout import JSON_SCHEMA_VERSION
from evocaslab_brandkit.report import make_report, read_registry, summary
from tests.dtcg import validate

runner = CliRunner()

REGISTRY = """\
repos:
  - url: https://github.com/acme/web-app.git
    tags: [vue]
  - url: https://github.com/acme/lib.git
    tags: [rust]
  - url: git@github.com:acme/missing.git
"""


def _registry(tmp_path: Path) -> Path:
    shared = tmp_path / "hq" / "registry" / "shared"
    shared.mkdir(parents=True)
    (shared / "work.yaml").write_text(REGISTRY, encoding="utf-8")
    (shared / "personal.yaml").write_text("repos: []\n", encoding="utf-8")
    (tmp_path / "hq" / "repos" / "acme" / "lib").mkdir(parents=True)
    app_dir = tmp_path / "hq" / "repos" / "acme" / "web-app"
    app_dir.mkdir(parents=True)
    return tmp_path / "hq" / "registry"


def test_read_registry_parses_urls_and_tags(tmp_path: Path) -> None:
    registry = _registry(tmp_path)
    found = read_registry([registry / "shared" / "work.yaml"])
    assert found == [("acme/web-app", ["vue"]), ("acme/lib", ["rust"]), ("acme/missing", [])]


def test_report_without_kits(tmp_path: Path) -> None:
    items = make_report(_registry(tmp_path))
    statuses = {i.repo: i.status for i in items}
    assert statuses == {"acme/web-app": "no-kit", "acme/lib": "no-kit", "acme/missing": "not-cloned"}
    assert summary(items)["web_apps"] == 1
    assert summary(items)["with_kit"] == 0


def test_report_finds_a_kit_and_is_read_only(tmp_path: Path) -> None:
    registry = _registry(tmp_path)
    app_dir = tmp_path / "hq" / "repos" / "acme" / "web-app"
    assert runner.invoke(app, ["init", str(app_dir)]).exit_code == 0
    before = sorted(p.relative_to(app_dir).as_posix() for p in app_dir.rglob("*"))
    result = runner.invoke(app, ["report", str(registry), "--json"])
    assert result.exit_code == 0, result.output
    document = json.loads(result.output)
    assert document["schema_version"] == JSON_SCHEMA_VERSION
    assert document["summary"]["with_kit"] == 1
    repo = next(r for r in document["repos"] if r["repo"] == "acme/web-app")
    assert repo["kits"][0]["path"] == "brand"
    assert "favicon.ico" in repo["kits"][0]["missing_files"]
    assert repo["status"] == "warnings"
    assert sorted(p.relative_to(app_dir).as_posix() for p in app_dir.rglob("*")) == before
    text = runner.invoke(app, ["report", str(registry)])
    assert "1 with a kit" in text.output


def test_report_bad_registry_exits_2(tmp_path: Path) -> None:
    result = runner.invoke(app, ["report", str(tmp_path)])
    assert result.exit_code == 2


def test_colour_helpers() -> None:
    assert lighten("#000000", 0.5) == "#808080"
    assert darken("#FFFFFF", 0.9) == "#191919"
    assert lighten("#f00") == "#FF9999"


def test_init_from_guesses_assets_and_colours(tmp_path: Path) -> None:
    public = tmp_path / "public"
    public.mkdir()
    (public / "favicon.svg").write_text(
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><circle cx="16" cy="16" r="12" fill="#C2410C"/></svg>',
        encoding="utf-8",
    )
    (public / "logo.svg").write_text(
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="48" height="48" fill="#C2410C"/></svg>',
        encoding="utf-8",
    )
    (public / "manifest.json").write_text(
        json.dumps({"name": "Demo App", "theme_color": "#C2410C", "background_color": "#FFF7ED"}),
        encoding="utf-8",
    )
    result = runner.invoke(app, ["init", str(tmp_path), "--from", str(tmp_path)])
    assert result.exit_code == 0, result.output
    assert "guessed:" in result.output
    assert "public/logo.svg copied to masters/mark.svg" in result.output
    assert "maskable: nothing found" in result.output
    brand = load_brand(tmp_path / "brand")
    assert brand.name["en"] == "Demo App"
    assert brand.roles["primary"].light == "#C2410C"
    assert "#0F766E" not in (tmp_path / "brand" / "masters" / "still.svg").read_text(encoding="utf-8")
    assert runner.invoke(app, ["check", str(tmp_path)]).exit_code == 0


def test_init_from_an_empty_app_keeps_the_sample(tmp_path: Path) -> None:
    result = runner.invoke(app, ["init", str(tmp_path), "--from", str(tmp_path)])
    assert result.exit_code == 0, result.output
    assert "name: not found" in result.output
    assert "primary: not found" in result.output


# region v0.2 adopter fixes


def _kit(tmp_path: Path) -> Path:
    assert runner.invoke(app, ["init", str(tmp_path)]).exit_code == 0
    return tmp_path / "brand"


def _edit(kit: Path, old: str, new: str) -> None:
    path = kit / "brand.yaml"
    text = path.read_text(encoding="utf-8")
    assert old in text
    path.write_text(text.replace(old, new, 1), encoding="utf-8")


def test_client_audience_hides_developer_parts(tmp_path: Path) -> None:
    kit = _kit(tmp_path)
    _edit(kit, "book:\n", "book:\n  audience: client\n")
    out = tmp_path / "book.html"
    result = runner.invoke(app, ["preview", str(tmp_path), "--out", str(out)])
    assert result.exit_code == 0, result.output
    html = re.sub(r"<(script|style)>.*?</\1>", "", out.read_text(encoding="utf-8"), flags=re.DOTALL)
    for banned in ("brandkit", "Fallback picks", "tokens.css", "<footer"):
        assert banned not in html, banned
    assert not (kit / "generated" / "brand-book.html").exists()


def test_preview_in_generated_survives_build_and_check(tmp_path: Path) -> None:
    kit = _kit(tmp_path)
    assert runner.invoke(app, ["build", str(tmp_path)]).exit_code == 0
    assert runner.invoke(app, ["preview", str(tmp_path)]).exit_code == 0
    again = runner.invoke(app, ["build", str(tmp_path)])
    assert again.exit_code == 0
    assert (kit / "generated" / "brand-book.html").is_file()
    assert "generated-stale" not in runner.invoke(app, ["check", str(tmp_path)]).output


def test_role_collision_is_a_warning_and_a_colour_map_silences_it(tmp_path: Path) -> None:
    kit = _kit(tmp_path)
    _edit(kit, '  surface:    {light: "#F1F5F4"', '  surface:    {light: "#FFFFFF"')
    result = runner.invoke(app, ["check", str(tmp_path)])
    assert result.exit_code == 0, result.output
    assert "colour-map-ambiguous" in result.output
    _edit(kit, "roles:\n", 'colour_map: {"#FFFFFF": paper}\nroles:\n')
    assert "colour-map-ambiguous" not in runner.invoke(app, ["check", str(tmp_path)]).output


def test_asset_colour_map_and_dark_master(tmp_path: Path) -> None:
    kit = _kit(tmp_path)
    dark = (kit / "masters" / "mark.svg").read_text(encoding="utf-8").replace("#0F766E", "#123456")
    (kit / "masters" / "mark-night.svg").write_text(dark, encoding="utf-8")
    _edit(kit, "path: masters/mark.svg,", "path: masters/mark.svg, dark_path: masters/mark-night.svg,")
    assert runner.invoke(app, ["build", str(tmp_path)]).exit_code == 0
    built = (kit / "generated" / "mark-dark.svg").read_text(encoding="utf-8").upper()
    assert "#123456" in built
    _edit(kit, "dark_path: masters/mark-night.svg,", "dark_path: masters/missing.svg,")
    assert "dark-master" in runner.invoke(app, ["check", str(tmp_path)]).output


def test_extra_tokens_reach_css_and_json(tmp_path: Path) -> None:
    kit = _kit(tmp_path)
    _edit(kit, "roles:\n", "tokens:\n  radius: {sm: 4px, md: 8px}\n  weight: {bold: 700}\nroles:\n")
    assert runner.invoke(app, ["build", str(tmp_path)]).exit_code == 0
    css = (kit / "generated" / "tokens.css").read_text(encoding="utf-8")
    assert "--radius-md: 8px;" in css
    assert "--weight-bold: 700;" in css
    document = json.loads((kit / "generated" / "tokens.json").read_text(encoding="utf-8"))
    assert document["radius"]["sm"] == {"$type": "dimension", "$value": {"value": 4, "unit": "px"}}
    assert document["weight"]["bold"] == {"$type": "number", "$value": 700}
    assert validate(document) == []


def test_token_names_may_start_with_a_digit(tmp_path: Path) -> None:
    kit = _kit(tmp_path)
    _edit(kit, "roles:\n", 'tokens:\n  space: {"1": 4px, "7": 48px}\n  text: {2xl: 2.25rem}\nroles:\n')
    assert runner.invoke(app, ["check", str(tmp_path)]).exit_code == 0
    assert runner.invoke(app, ["build", str(tmp_path)]).exit_code == 0
    css = (kit / "generated" / "tokens.css").read_text(encoding="utf-8")
    assert "--space-1: 4px;" in css
    assert "--text-2xl: 2.25rem;" in css
    document = json.loads((kit / "generated" / "tokens.json").read_text(encoding="utf-8"))
    assert validate(document) == []


def test_token_group_names_still_start_with_a_letter(tmp_path: Path) -> None:
    kit = _kit(tmp_path)
    _edit(kit, "roles:\n", "tokens:\n  2col: {sm: 4px}\nroles:\n")
    assert runner.invoke(app, ["check", str(tmp_path)]).exit_code != 0


def test_unquoted_on_key_is_accepted() -> None:
    sample = (Path(__file__).parent.parent / "src/evocaslab_brandkit/templates/init/brand.yaml").read_text(
        encoding="utf-8"
    )
    assert "background: surface" in sample
    brand = parse_brand(sample.replace("background: surface", "on: surface"))
    assert brand.book.usage is not None
    assert any(rule.background == "surface" for rule in brand.book.usage.rules)


# endregion
