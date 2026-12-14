"""The docs page (docs/site/, HQ practices/docs-site.md): required files, nothing from the network, real output."""

import re
from html.parser import HTMLParser
from pathlib import Path
from typing import override

import pytest
from typer.testing import CliRunner

from brandforge.cli import app
from tests.conftest import edit_brand

ROOT = Path(__file__).parent.parent
SITE = ROOT / "docs/site"
BASE = "https://docs.evocaslab.com/brandforge/"
PAGES = ("index.html", "404.html")
CSP_DIRECTIVES = ("default-src 'none'", "style-src 'self'", "img-src 'self'")


class Page(HTMLParser):
    def __init__(self, text: str) -> None:
        super().__init__()
        self.tags: list[tuple[str, dict[str, str]]] = []
        self.outputs: list[str] = []  # the text of every <pre> that shows a command with its output
        self._pre: list[str] | None = None
        self._has_command = False
        self.feed(text)

    @override
    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        values = {name: value or "" for name, value in attrs}
        self.tags.append((tag, values))
        if tag == "pre":
            self._pre, self._has_command = [], False
        elif values.get("class") == "cmd":
            self._has_command = True

    @override
    def handle_endtag(self, tag: str) -> None:
        if tag == "pre" and self._pre is not None:
            if self._has_command:
                self.outputs.append("".join(self._pre))
            self._pre = None

    @override
    def handle_data(self, data: str) -> None:
        if self._pre is not None:
            self._pre.append(data)


def page(name: str) -> Page:
    return Page((SITE / name).read_text(encoding="utf-8"))


def published() -> set[str]:
    """What the site serves: docs/site/ plus the files pages.yml copies into _site/."""
    workflow = (ROOT / ".github/workflows/pages.yml").read_text(encoding="utf-8")
    copies = re.findall(r"^\s+cp (\S+) _site/(\S+)$", workflow, re.MULTILINE)
    assert all((ROOT / source).is_file() for source, _ in copies)
    return {target for _, target in copies} | {path.name for path in SITE.iterdir()}


def test_required_files_and_head_tags() -> None:
    assert {
        "index.html",
        "404.html",
        "llms.txt",
        "sitemap.xml",
        "style.css",
        "favicon.svg",
        "og.png",
    } <= published()
    assert f"<loc>{BASE}</loc>" in (SITE / "sitemap.xml").read_text(encoding="utf-8")
    tags = page("index.html").tags
    links = {values["rel"]: values["href"] for tag, values in tags if tag == "link"}
    assert links["canonical"] == BASE
    assert links["icon"] == "favicon.svg"
    metas = {values.get("name") or values.get("property") for tag, values in tags if tag == "meta"}
    assert {"viewport", "description", "og:title", "og:description"} <= metas
    hrefs = {values["href"] for tag, values in tags if tag == "a"}
    assert {"https://docs.evocaslab.com/", "https://github.com/evocaslab/brandforge"} <= hrefs


@pytest.mark.parametrize("name", PAGES)
def test_page_loads_nothing_from_elsewhere(name: str) -> None:
    tags = page(name).tags
    first_meta = next(values for tag, values in tags if tag == "meta")
    assert first_meta.get("http-equiv") == "Content-Security-Policy"
    assert all(directive in first_meta["content"] for directive in CSP_DIRECTIVES)
    served = published()
    for tag, values in tags:
        assert tag not in {"script", "style", "iframe", "object", "embed"}
        assert not [attr for attr in values if attr == "style" or attr.startswith("on")]
        loaded = values.get("src") or (
            values.get("href") if tag == "link" and values["rel"] != "canonical" else None
        )
        if loaded:
            assert loaded.removeprefix("/brandforge/") in served, loaded


def test_links_and_anchors_resolve() -> None:
    tags = page("index.html").tags
    ids = {values["id"] for _, values in tags if "id" in values}
    served = published() | {"schemas/brand.schema.json"}
    for tag, values in tags:
        if tag != "a":
            continue
        href = values["href"]
        if href.startswith("#"):
            assert href[1:] in ids, href
        elif not href.startswith("https://"):
            assert href in served, href


def test_example_output_is_real(tmp_path: Path, fake_resvg: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """Every output line on the page is a line the CLI prints in the session the page describes."""
    monkeypatch.setenv("BRANDFORGE_RESVG", str(fake_resvg))
    monkeypatch.chdir(tmp_path)
    runner = CliRunner()
    printed: set[str] = set()

    def run(*args: str) -> None:
        printed.update(runner.invoke(app, list(args)).output.splitlines())

    run("--version")
    run("init", ".")
    run("check", ".")
    run("build", ".")
    run("check", ".")
    run("build", ".")
    run("resolve", "animated", "64", "dark", "--reduced-motion")
    edit_brand(tmp_path / "brand", 'muted:      {light: "#4B5F5A"', 'muted:      {light: "#8A9A95"')
    run("check", ".")

    shown = [line for block in page("index.html").outputs for line in block.splitlines()]
    assert shown
    missing = [line for line in shown if line not in printed and line != "..." and not line.startswith("$ ")]
    assert not missing
