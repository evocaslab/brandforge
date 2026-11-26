"""`book --folio`: the folio fragment pair conforms to folio's manifest v1 rules (a port of folio-core's checks)."""

import hashlib
import json
import shutil
from html.parser import HTMLParser
from pathlib import Path
from typing import override

import pytest
from typer.testing import CliRunner

from evocaslab_brandkit.cli import app
from evocaslab_brandkit.config import load_brand
from evocaslab_brandkit.folio import render_folio

runner = CliRunner()
REPO_KIT = Path(__file__).resolve().parents[1] / "brand"
BANNED = {"script", "iframe", "object", "embed", "base", "meta", "link", "html", "head", "body", "style"}


class _Tags(HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.tags: list[tuple[str, dict[str, str]]] = []

    @override
    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        self.tags.append((tag, {k: v or "" for k, v in attrs}))


def _tags(html: str) -> list[tuple[str, dict[str, str]]]:
    parser = _Tags()
    parser.feed(html)
    return parser.tags


type Tags = list[tuple[str, dict[str, str]]]


def _html_problems(tags: Tags, prefix: str) -> list[str]:
    """Banned elements and attributes, headings above the base, id prefixes and uniqueness, in-fragment links."""
    out: list[str] = []
    ids: set[str] = set()
    for name, attrs in tags:
        if name in BANNED:
            out.append(f"<{name}>")
        out.extend(f"{a} on <{name}>" for a in attrs if a.startswith("on"))
        if name in {"h1", "h2"}:
            out.append(f"<{name}> above heading_base")
        if "id" in attrs:
            if not attrs["id"].startswith(prefix):
                out.append(f"id {attrs['id']}")
            if attrs["id"] in ids:
                out.append(f"id {attrs['id']} twice")
            ids.add(attrs["id"])
    for _, attrs in tags:
        target = attrs.get("href", "").removeprefix("#")
        if attrs.get("href", "").startswith("#") and target and target not in ids:
            out.append(f"link #{target}")
    return out


def _problems(page: Path, frag_id: str = "brand") -> list[str]:
    """folio-core's `fragment_problems` plus the loader's hash checks, against the page languages of the manifest."""
    manifest = json.loads((page / f"{frag_id}.fragment.json").read_text(encoding="utf-8"))
    tags = _tags((page / f"{frag_id}.fragment.html").read_text(encoding="utf-8"))
    out: list[str] = []
    if manifest["folio_fragment"] != 1 or manifest["id"] != frag_id:
        out.append("version or id")
    if manifest["theme_attr"] != "data-theme" or not manifest["lang_attr"].startswith("data-"):
        out.append("attributes")
    if not 3 <= manifest["heading_base"] <= 6:
        out.append("heading_base")
    out += _html_problems(tags, f"{frag_id}-")
    langs = manifest["languages"]
    for section in manifest["sections"]:
        if not any(n == "section" and a.get("id") == section["id"] for n, a in tags):
            out.append(f"section {section['id']} missing")
        out.extend(
            f"{section['id']} untitled in {c}" for c in langs if not section["title"].get(c, "").strip()
        )
    for entry in [
        *manifest["sources"],
        *({"path": f["file"], "sha256": f["sha256"]} for f in manifest["fonts"]),
    ]:
        assert not entry["path"].startswith(("/", "..")), entry["path"]
        if hashlib.sha256((page / entry["path"]).read_bytes()).hexdigest() != entry["sha256"]:
            out.append(f"hash {entry['path']}")
    if not (page / manifest["tokens_css"]).is_file():
        out.append("tokens_css")
    return out


@pytest.fixture
def page(kit: Path) -> Path:
    """The sample kit's project folder with the fragment pair written into it (the kit is inside the page)."""
    result = runner.invoke(app, ["book", str(kit.parent), "--folio", str(kit.parent)])
    assert result.exit_code == 0, result.output
    return kit.parent


def test_the_pair_conforms(page: Path) -> None:
    assert _problems(page) == []
    manifest = json.loads((page / "brand.fragment.json").read_text(encoding="utf-8"))
    assert manifest["generator"]["name"] == "brandkit"
    assert manifest["languages"] == ["uk", "en"]
    assert {s["id"] for s in manifest["sections"]} >= {"brand-assets", "brand-colours", "brand-type"}
    assert all(s["level"] == 3 for s in manifest["sections"])
    assert {"path": "brand/brand.yaml", "sha256": manifest["sources"][0]["sha256"]} == manifest["sources"][0]


def test_the_html_has_no_style_script_or_replay_buttons(page: Path) -> None:
    html = (page / "brand.fragment.html").read_text(encoding="utf-8")
    assert html.startswith('<section class="bk-book" id="brand-book" aria-labelledby="brand-title">')
    assert "<style" not in html
    assert "<script" not in html
    assert "btn replay" not in html
    assert 'data-lang="uk" lang="uk"' in html
    css = (page / "brand.tokens.css").read_text(encoding="utf-8")
    assert ".bk-book" in css
    assert "@font-face" not in css  # folio writes one per font file
    assert ".bk-book h3" in css  # the template's heading rules moved down with the headings


def test_a_second_run_writes_nothing(page: Path) -> None:
    before = {p: p.stat().st_mtime_ns for p in page.glob("brand.*")}
    result = runner.invoke(app, ["book", str(page), "--folio", str(page)])
    assert result.exit_code == 0
    assert "0 written, 3 unchanged" in result.output
    assert {p: p.stat().st_mtime_ns for p in page.glob("brand.*")} == before


def test_an_edit_changes_the_source_hash(kit: Path) -> None:
    out = kit.parent
    first = render_folio(kit, load_brand(kit), out).files["brand.fragment.json"]
    with (kit / "brand.yaml").open("a", encoding="utf-8") as fh:
        fh.write("# edited\n")
    assert render_folio(kit, load_brand(kit), out).files["brand.fragment.json"] != first


def test_fonts_are_listed_by_hash_and_copied_when_the_kit_is_outside(tmp_path: Path) -> None:
    project = tmp_path / "app"
    shutil.copytree(REPO_KIT, project / "brand")
    inside = render_folio(project / "brand", load_brand(project / "brand"), project)
    fonts = json.loads(inside.files["brand.fragment.json"])["fonts"]
    assert len(fonts) == len(list((REPO_KIT / "fonts").glob("*.woff2")))
    assert all(f["file"].startswith("brand/fonts/") for f in fonts)
    page = tmp_path / "page"
    result = runner.invoke(app, ["book", str(project), "--folio", str(page)])
    assert result.exit_code == 0, result.output
    manifest = json.loads((page / "brand.fragment.json").read_text(encoding="utf-8"))
    assert all(f["file"].startswith("fonts/") for f in manifest["fonts"])
    assert manifest["sources"] == []
    assert "not listed" in result.output
    assert _problems(page) == []


def test_a_custom_id_prefixes_everything(kit: Path) -> None:
    result = runner.invoke(app, ["book", str(kit.parent), "--folio", str(kit.parent), "--id", "kit"])
    assert result.exit_code == 0, result.output
    assert _problems(kit.parent, "kit") == []


def test_a_bad_id_is_a_usage_error(kit: Path) -> None:
    result = runner.invoke(app, ["book", str(kit.parent), "--folio", str(kit.parent), "--id", "../x"])
    assert result.exit_code == 2
