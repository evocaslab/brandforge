"""The brand book: sections, translated variant labels, and the embeddable fragment."""

# pyright: reportPrivateUsage=false

import base64
import re
from pathlib import Path

import pytest
from typer.testing import CliRunner

from evocaslab_brandkit.cli import app
from evocaslab_brandkit.config import load_brand
from evocaslab_brandkit.preview import _language_menu, _Page, render_fragment, render_preview
from evocaslab_brandkit.scope import _blocks, scope_css
from tests.conftest import edit_brand

runner = CliRunner()


def _selectors(css: str) -> list[str]:
    """Every selector of a stylesheet, looking inside @media/@supports but not at keyframes."""
    out: list[str] = []
    for prelude, body in _blocks(css):
        if prelude.startswith(("@media", "@supports")):
            out.extend(_selectors(body))
        elif not prelude.startswith("@"):
            out.extend(part.strip() for part in re.split(r",(?![^(]*\))", prelude))
    return out


def _styles(html: str) -> list[str]:
    return re.findall(r"<style[^>]*>(.*?)</style>", html, flags=re.DOTALL)


def _visible_text(html: str) -> str:
    body = re.sub(r"<(script|style)[^>]*>.*?</\1>", "", html, flags=re.DOTALL)
    return re.sub(r"<[^>]+>", " ", body)


# --- scope ---------------------------------------------------------------------------------------------------


def test_scope_prefixes_rules_and_keeps_keyframes() -> None:
    css = (
        "a,b:not(.x){color:red}@media (min-width:1px){p{margin:0}}@keyframes k{from{opacity:0}to{opacity:1}}"
    )
    out = scope_css(css, ".r")
    assert ".r a,.r b:not(.x){color:red}" in out
    assert "@media (min-width:1px){.r p{margin:0}}" in out
    assert "@keyframes k{from{opacity:0}to{opacity:1}}" in out


def test_scope_keeps_host_state_in_front() -> None:
    out = scope_css(':root[data-theme="dark"] .on-light{display:none}body{color:red}', ".r")
    assert ':root[data-theme="dark"] .r .on-light{display:none}' in out
    assert ".r{color:red}" in out


# --- book sections in the standalone page -------------------------------------------------------------------


@pytest.fixture
def html(kit: Path) -> str:
    return render_preview(kit, load_brand(kit))


def test_page_has_the_book_sections(html: str) -> None:
    for section in ("story", "candidates", "usage", "downloads", "voice"):
        assert f'id="{section}"' in html
    assert "Plainware" in html
    assert "Keep a quarter" in html
    assert "ex-stretch" in html
    assert 'download="mark.svg"' in html
    assert "plain word" in html  # the voice section file, English
    assert "просте слово" in html  # and Ukrainian


def test_generated_variant_labels_are_translated(html: str) -> None:
    assert "(один колір)" in html
    assert "(фавікон)" in html
    assert "(1 colour)" in html


def test_language_menu_is_hidden_with_one_language(kit: Path) -> None:
    brand = load_brand(kit)
    assert 'data-menu="language"' in _language_menu(_Page(brand))
    one = brand.model_copy(update={"languages": brand.languages[1:]})
    assert _language_menu(_Page(one)) == ""


def test_tool_is_not_named_when_the_footer_is_off(kit: Path) -> None:
    assert "brandkit" in _visible_text(render_preview(kit, load_brand(kit))).lower()  # the footer
    edit_brand(kit, "  footer: true", "  footer: false")
    page = render_preview(kit, load_brand(kit))
    assert "brandkit" not in _visible_text(page).lower()
    title = re.search(r"<title>(.*?)</title>", page, flags=re.DOTALL)
    assert title is not None
    assert "brandkit" not in title.group(1).lower()


def test_tool_is_not_named_in_the_fragment_when_the_footer_is_off(kit: Path) -> None:
    edit_brand(kit, "  footer: true", "  footer: false")
    assert "brandkit" not in _visible_text(render_fragment(kit, load_brand(kit))).lower()


def test_print_button_and_note_are_present(html: str) -> None:
    assert 'id="print"' in html
    assert 'id="print-note"' in html
    assert "@media print" in html
    assert "beforeprint" in html


# --- fragment ------------------------------------------------------------------------------------------------


@pytest.fixture
def fragment(kit: Path) -> str:
    return render_fragment(kit, load_brand(kit))


def test_fragment_is_one_section_without_document_parts(fragment: str) -> None:
    assert fragment.startswith('<section class="bk-book"')
    assert fragment.rstrip().endswith("</section>")
    for banned in ("<html", "<head", "<body", "<link", "<meta"):
        assert banned not in fragment
    assert fragment.count("<script") == 1  # the replay script, last in the section, no src
    assert "<script src" not in fragment
    assert fragment.rstrip().endswith("</script></section>")
    assert 'id="main"' not in fragment
    assert 'id="bk-assets"' in fragment
    assert 'id="assets"' not in fragment


def test_fragment_css_never_leaks_outside_the_root(fragment: str) -> None:
    selectors = [sel for css in _styles(fragment) for sel in _selectors(css)]
    assert selectors
    leaks = [sel for sel in selectors if ".bk-book" not in sel]
    assert leaks == []
    assert not [
        sel
        for sel in selectors
        if sel.split(" ")[0] in {"html", "body", "*", ":root"} and ".bk-book" not in sel
    ]


def _decoded_cells(fragment: str) -> list[str]:
    """The SVG text of every animation `<img>` (light and dark) in the fragment."""
    pattern = r'<img class="on-(?:light|dark)" alt="" src="data:image/svg\+xml;base64,([^"]+)"'
    return [base64.b64decode(payload).decode("utf-8") for payload in re.findall(pattern, fragment)]


def test_fragment_animations_are_isolated_images_not_inline_svg(fragment: str) -> None:
    """Animated SVG CSS stays inside a data-URI `<img>`, so cells cannot collide on class or keyframe names."""
    assert 'class="anim-cell' in fragment
    assert not re.search(r"<svg[^>]*>[^<]*<style", fragment)
    cells = _decoded_cells(fragment)
    assert any("@keyframes" in svg for svg in cells)
    for tag in re.findall(r'<img class="on-(?:light|dark)"[^>]*>', fragment):
        assert 'alt=""' in tag  # decorative: the cell's heading and Replay button name it


def test_fragment_every_animated_cell_has_a_named_replay_button(fragment: str) -> None:
    cells = re.findall(r'<figure class="anim-cell.*?</figure>', fragment, flags=re.DOTALL)
    assert len(cells) >= 1
    for cell in cells:
        button = re.search(r'<button type="button" class="btn replay">.*?</button>', cell, flags=re.DOTALL)
        assert button is not None
        text = button.group(0)
        assert 'class="sr"' in text  # the asset's name, so each button is distinct for a screen reader
        for lang in ("uk", "en"):  # the visible label and the asset name exist in both languages
            assert text.count(f'lang="{lang}"') >= 2


def test_fragment_loads_nothing_from_the_network(fragment: str) -> None:
    cleaned = fragment.replace("http://www.w3.org/2000/svg", "")
    assert "http://" not in cleaned
    assert "https://" not in cleaned
    assert not re.search(r"""(?:src|href)\s*=\s*["']?(?:https?:)?//""", cleaned)
    assert "@import" not in cleaned
    assert "url(http" not in cleaned
    for match in re.findall(r'(?:src|href)="([^"]+)"', fragment):
        assert match.startswith(("data:", "#"))


def test_fragment_follows_the_host_attributes(kit: Path) -> None:
    brand = load_brand(kit)
    default = render_fragment(kit, brand)
    assert '[lang="uk"] .bk-book' in default
    assert ':root[data-theme="dark"] .bk-book' in default
    custom = render_fragment(kit, brand, lang_attr="data-locale", theme_attr="data-mode")
    assert '[data-locale="uk"] .bk-book' in custom
    assert ':root[data-mode="dark"] .bk-book' in custom
    assert "data-theme" not in custom.replace("data-theme-", "")


def test_fragment_renders_every_language(fragment: str) -> None:
    assert 'data-lang="uk"' in fragment
    assert 'data-lang="en"' in fragment
    assert "Приклад Ко" in fragment


def test_fragment_prints_in_light_without_motion(fragment: str) -> None:
    assert "@media print" in fragment
    assert "animation:none!important" in fragment.replace(" ", "")


def test_fragment_is_deterministic(kit: Path) -> None:
    brand = load_brand(kit)
    assert render_fragment(kit, brand) == render_fragment(kit, brand)


def test_fragment_cli_writes_the_same_bytes_twice(kit: Path, tmp_path: Path) -> None:
    target = tmp_path / "out" / "book.html"
    first = runner.invoke(app, ["preview", str(kit.parent), "--fragment", str(target)])
    assert first.exit_code == 0
    data = target.read_bytes()
    stamp = target.stat().st_mtime_ns
    assert runner.invoke(app, ["preview", str(kit.parent), "--fragment", str(target)]).exit_code == 0
    assert target.read_bytes() == data
    assert target.stat().st_mtime_ns == stamp  # not rewritten when unchanged
    assert not (kit / "generated/brand-book.html").exists()


def test_fragment_cli_rejects_a_bad_attribute_name(kit: Path, tmp_path: Path) -> None:
    result = runner.invoke(
        app, ["preview", str(kit.parent), "--fragment", str(tmp_path / "b.html"), "--lang-attr", "a b"]
    )
    assert result.exit_code == 2
