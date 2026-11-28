import json
import re
from pathlib import Path
from typing import TypedDict, cast

import pytest
from typer.testing import CliRunner

from brandforge.assets import AssetRecord, resolve
from brandforge.build import build
from brandforge.cli import app
from brandforge.config import load_brand
from brandforge.jsonout import JSON_SCHEMA_VERSION
from brandforge.preview import render_preview
from brandforge.preview_text import UI


class Case(TypedDict):
    name: str
    form: str
    size: int
    theme: str
    reduced_motion: bool
    path: str | None
    matched: str | None


VECTORS = json.loads((Path(__file__).parent / "data/resolve-vectors.json").read_text(encoding="utf-8"))
runner = CliRunner()
AGENT_HELP_MAX_LINES = 150


def _records() -> list[AssetRecord]:
    return [
        AssetRecord(
            r["id"],
            r["form"],
            r["theme"],
            r["path"],
            generated=r["path"].startswith("generated/"),
            animated=r["animated"],
            base="mark" if r["id"] == "mark-mono" else "",
        )
        for r in VECTORS["records"]
    ]


@pytest.mark.parametrize("case", cast("list[Case]", VECTORS["cases"]), ids=lambda c: c["name"])
def test_resolve_vectors(case: Case) -> None:
    picked = resolve(
        _records(), case["form"], case["size"], case["theme"], reduced_motion=case["reduced_motion"]
    )
    if case["path"] is None:
        assert picked is None
    else:
        assert picked is not None
        assert picked.record.path == case["path"]
        assert picked.form == case["matched"]


def test_resolve_is_pure() -> None:
    items = _records()
    first = resolve(items, "mark", 16, "dark")
    assert first == resolve(items, "mark", 16, "dark")
    assert len(items) == len(_records())


def test_ui_strings_have_the_same_keys_in_every_language() -> None:
    assert set(UI["en"]) == set(UI["uk"])


# --- preview -----------------------------------------------------------------------------------------------


@pytest.fixture
def html(kit: Path) -> str:
    return render_preview(kit, load_brand(kit))


def test_preview_is_self_contained(html: str) -> None:
    assert not re.search(r"""(?:src|href)\s*=\s*["']?(?:https?:)?//""", html)
    assert "url(http" not in html
    assert "@import" not in html
    assert "<link" not in html
    assert "fetch(" not in html
    assert "XMLHttpRequest" not in html


def test_preview_switchers_are_icon_menus(html: str) -> None:
    assert 'data-menu="language"' in html
    assert 'data-menu="theme"' in html
    assert html.count('role="menuitemradio"') == 5
    assert html.count('aria-haspopup="menu"') == 2
    assert 'aria-expanded="false"' in html
    for key in ("ArrowDown", "ArrowUp", "Home", "End", "Escape"):
        assert key in html
    assert "min-height: 44px" in html
    assert ":focus-visible" in html
    assert "localStorage" in html
    assert "navigator.languages" in html
    assert "prefers-color-scheme" in html
    assert "root.lang" in html


def test_preview_has_both_languages_and_every_section(html: str) -> None:
    assert 'data-lang="uk"' in html
    assert 'data-lang="en"' in html
    assert "Example Co" in html
    assert "Приклад Ко" in html
    for section in ("assets", "animation", "colours", "contrast", "type", "resolve", "files"):
        assert f'id="{section}"' in html
    assert 'class="btn replay"' in html
    assert re.search(r"\d+\.\d\d:1", html)
    for size in ("s16", "s32", "s64"):
        assert size in html
    assert "c-circle" in html
    assert "c-rounded" in html


def test_preview_cli_writes_file(kit: Path) -> None:
    result = runner.invoke(app, ["preview", str(kit.parent)])
    assert result.exit_code == 0
    assert (kit / "generated/brand-book.html").is_file()


# --- cli ----------------------------------------------------------------------------------------------------


def test_cli_help_and_version() -> None:
    assert runner.invoke(app, ["--version"]).stdout.startswith("brandforge ")
    assert runner.invoke(app, ["--help"]).exit_code == 0


def test_cli_init_then_refuses_second_time(tmp_path: Path) -> None:
    assert runner.invoke(app, ["init", str(tmp_path)]).exit_code == 0
    assert (tmp_path / "brand/brand.yaml").is_file()
    again = runner.invoke(app, ["init", str(tmp_path)])
    assert again.exit_code == 2
    assert runner.invoke(app, ["init", str(tmp_path), "--force"]).exit_code == 0


def test_cli_check_exit_codes(kit: Path, tmp_path: Path) -> None:
    assert runner.invoke(app, ["check", str(kit.parent)]).exit_code == 0
    assert runner.invoke(app, ["check", str(kit.parent), "--strict"]).exit_code == 1
    assert runner.invoke(app, ["check", str(tmp_path / "nothing")]).exit_code == 2
    (kit / "masters/mark.svg").unlink()
    assert runner.invoke(app, ["check", str(kit.parent)]).exit_code == 1


def test_cli_check_json(kit: Path) -> None:
    result = runner.invoke(app, ["check", str(kit.parent), "--json"])
    document = json.loads(result.stdout)
    assert document["ok"] is True
    assert document["schema_version"] == JSON_SCHEMA_VERSION


def test_cli_agent_help_names_every_command_and_the_json_contract() -> None:
    result = runner.invoke(app, ["agent-help"])
    assert result.exit_code == 0
    lines = result.stdout.splitlines()
    assert len(lines) < AGENT_HELP_MAX_LINES
    commands = {c.name for c in app.registered_commands if not c.hidden} | {"dev"}
    for name in commands:
        assert f"brandforge {name}" in result.stdout, name
    assert f"schema_version {JSON_SCHEMA_VERSION}" in result.stdout
    assert "EXIT CODES" in result.stdout


def test_cli_build_and_build_check(kit: Path, monkeypatch: pytest.MonkeyPatch, fake_resvg: Path) -> None:
    monkeypatch.setenv("BRANDFORGE_RESVG", str(fake_resvg))
    assert runner.invoke(app, ["build", str(kit.parent), "--check"]).exit_code == 1
    first = runner.invoke(app, ["build", str(kit.parent)])
    assert first.exit_code == 0
    assert "written" in first.stdout
    assert runner.invoke(app, ["build", str(kit.parent), "--check"]).exit_code == 0
    second = runner.invoke(app, ["build", str(kit.parent)])
    assert "0 written" in second.stdout


def test_cli_build_reports_missing_resvg(kit: Path, monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> None:
    monkeypatch.setenv("HOME", str(tmp_path))  # no ~/.cargo/bin/resvg from the machine
    monkeypatch.delenv("BRANDFORGE_RESVG", raising=False)
    monkeypatch.delenv("BRANDKIT_RESVG", raising=False)
    monkeypatch.setenv("PATH", "")
    result = runner.invoke(app, ["build", str(kit.parent)])
    assert result.exit_code == 0
    assert "resvg" in result.output


def test_cli_build_on_broken_config(kit: Path) -> None:
    (kit / "brand.yaml").write_text("schema: 9\n", encoding="utf-8")
    assert runner.invoke(app, ["build", str(kit.parent)]).exit_code == 1


def test_cli_resolve(kit: Path) -> None:
    build(kit, load_brand(kit), resvg_finder=lambda: None)
    plain = runner.invoke(app, ["resolve", "mark", "64", "light", "--dir", str(kit.parent)])
    assert plain.stdout.strip() == "masters/mark.svg"
    small = runner.invoke(app, ["resolve", "mark", "16", "light", "--dir", str(kit.parent)])
    assert small.stdout.strip() == "masters/small-mark.svg"
    reduced = runner.invoke(
        app, ["resolve", "animated", "64", "dark", "--reduced-motion", "--json", "--dir", str(kit.parent)]
    )
    assert json.loads(reduced.stdout)["path"] == "generated/still-dark.svg"
    assert json.loads(reduced.stdout)["schema_version"] == JSON_SCHEMA_VERSION
    nothing = runner.invoke(app, ["resolve", "banner", "64", "light", "--dir", str(kit.parent)])
    assert nothing.exit_code == 1
    assert (
        runner.invoke(
            app, ["resolve", "banner", "64", "light", "--json", "--dir", str(kit.parent)]
        ).stdout.strip()
        == f'{{"schema_version": {JSON_SCHEMA_VERSION}, "path": null}}'
    )


def test_cli_resolve_without_kit(tmp_path: Path) -> None:
    assert runner.invoke(app, ["resolve", "mark", "64", "light", "--dir", str(tmp_path)]).exit_code == 2
