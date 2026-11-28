# pyright: reportUnknownMemberType=false, reportUnknownVariableType=false, reportUnknownArgumentType=false
"""Real-browser checks of the preview page: menus, persistence, replay, print, tiles.

They run in Playwright's chrome-headless-shell (found in `~/.cache/ms-playwright` or via `BRANDFORGE_CHROME`) and are
skipped when no browser is present. A tiny local HTTP server gives the page a real origin (storage works).
"""

import functools
import http.server
import os
import threading
from collections.abc import Iterator
from pathlib import Path
from typing import override

import pytest
from playwright.sync_api import Page, sync_playwright
from typer.testing import CliRunner

from brandforge.cli import app


def _chrome() -> str | None:
    override = os.environ.get("BRANDFORGE_CHROME") or os.environ.get("BRANDKIT_CHROME")
    if override and Path(override).is_file():
        return override
    found = sorted(
        (Path.home() / ".cache/ms-playwright").glob("chromium_headless_shell-*/*/chrome-headless-shell")
    )
    return str(found[-1]) if found else None


CHROME = _chrome()
pytestmark = pytest.mark.skipif(CHROME is None, reason="no chrome-headless-shell (run `playwright install`)")


class _Quiet(http.server.SimpleHTTPRequestHandler):
    @override
    def log_message(self, format: str, *args: object) -> None:
        return


@pytest.fixture(scope="module")
def url(tmp_path_factory: pytest.TempPathFactory) -> Iterator[str]:
    root = tmp_path_factory.mktemp("site")
    runner = CliRunner()
    assert runner.invoke(app, ["init", str(root)]).exit_code == 0
    assert runner.invoke(app, ["preview", str(root), "--out", str(root / "index.html")]).exit_code == 0
    handler = functools.partial(_Quiet, directory=str(root))
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    yield f"http://127.0.0.1:{server.server_address[1]}/index.html"
    server.shutdown()
    server.server_close()
    thread.join(timeout=5)


@pytest.fixture
def page(url: str) -> Iterator[Page]:
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=CHROME)
        context = browser.new_context(viewport={"width": 1280, "height": 900})
        tab = context.new_page()
        tab.goto(url)
        yield tab
        browser.close()


def _open(page: Page, group: str) -> None:
    page.focus(f'[data-menu="{group}"] .mbtn')
    page.keyboard.press("Enter")


def test_theme_menu_keyboard_and_persistence(page: Page, url: str) -> None:
    _open(page, "theme")
    assert page.is_visible('[data-menu="theme"] .mlist')
    assert page.get_attribute('[data-menu="theme"] .mbtn', "aria-expanded") == "true"
    page.keyboard.press("Home")
    assert page.evaluate("document.activeElement.dataset.value") == "light"
    page.keyboard.press("ArrowDown")
    assert page.evaluate("document.activeElement.dataset.value") == "dark"
    page.keyboard.press("Enter")
    assert page.evaluate("document.documentElement.dataset.theme") == "dark"
    assert not page.is_visible('[data-menu="theme"] .mlist')
    assert page.evaluate("document.activeElement.className") == "mbtn"
    page.goto(url.split("#", maxsplit=1)[0])
    assert page.evaluate("document.documentElement.dataset.theme") == "dark"
    checked = page.get_attribute('[data-menu="theme"] [aria-checked="true"]', "data-value")
    assert checked == "dark"


def test_language_menu_escape_end_and_outside_click(page: Page) -> None:
    _open(page, "language")
    page.keyboard.press("End")
    assert page.evaluate("document.activeElement.getAttribute('lang')") == "en"
    page.keyboard.press("Escape")
    assert not page.is_visible('[data-menu="language"] .mlist')
    assert page.evaluate("document.activeElement.className") == "mbtn"
    page.keyboard.press("ArrowDown")
    assert page.is_visible('[data-menu="language"] .mlist')
    page.mouse.click(5, 600)
    assert not page.is_visible('[data-menu="language"] .mlist')
    _open(page, "language")
    page.keyboard.press("Home")
    page.keyboard.press("Space")
    assert page.evaluate("document.documentElement.lang") == "uk"


def test_language_menu_shows_one_menu_at_a_time(page: Page) -> None:
    _open(page, "language")
    page.click('[data-menu="theme"] .mbtn')
    assert page.is_visible('[data-menu="theme"] .mlist')
    assert not page.is_visible('[data-menu="language"] .mlist')


def test_menu_targets_are_at_least_40px(page: Page) -> None:
    for selector in ('[data-menu="theme"] .mbtn', '[data-menu="language"] .mbtn', "#print"):
        box = page.locator(selector).bounding_box()
        assert box is not None
        assert box["height"] >= 40, selector


_SRC = "document.querySelector('.anim-cell .on-light').getAttribute('src')"
_SVG = f"window.atob({_SRC}.split(',')[1])"


def test_every_animation_cell_is_large_and_has_a_named_replay_button(page: Page) -> None:
    cells = page.locator(".anim-cell")
    assert cells.count() >= 1
    for index in range(cells.count()):
        cell = cells.nth(index)
        cell.scroll_into_view_if_needed()
        box = cell.locator(".on-light").bounding_box()
        assert box is not None
        assert box["width"] >= 240
        name = cell.locator(".replay").inner_text()
        assert name.strip()
        assert cell.locator("img").first.get_attribute("alt") == ""


def test_replay_restarts_the_animation(page: Page) -> None:
    before = page.evaluate(_SRC)
    page.focus(".anim-cell .replay")
    page.keyboard.press("Enter")  # keyboard operable
    after = page.evaluate(_SRC)
    assert after != before
    assert page.evaluate(_SVG).startswith(page.evaluate(f"window.atob('{before.split(',')[1]}')"))


def test_reduced_motion_shows_a_note_and_replay_plays_a_short_version(page: Page) -> None:
    page.emulate_media(reduced_motion="reduce")
    assert page.is_visible(".motion-note")
    page.click(".anim-cell .replay")
    svg = page.evaluate(_SVG)
    assert "@media all" in svg
    assert "animation-duration:.9s" in svg


def test_animation_replays_once_when_scrolled_into_view(page: Page) -> None:
    page.evaluate("window.scrollTo(0, document.body.scrollHeight)")  # the first cell leaves the viewport
    page.wait_for_timeout(400)
    before = page.evaluate(_SRC)
    page.evaluate("document.querySelector('.anim-cell').scrollIntoView({block: 'center'})")
    page.wait_for_function(f"{_SRC} !== {before!r}", timeout=3000)


def test_print_note_appears_when_print_is_swallowed(page: Page) -> None:
    page.evaluate("window.print = function () {}")
    assert not page.is_visible("#print-note")
    page.click("#print")
    page.wait_for_selector("#print-note", state="visible", timeout=3000)


def test_print_media_shows_the_end_frame(page: Page) -> None:
    page.emulate_media(media="print")
    page.evaluate("window.dispatchEvent(new Event('beforeprint'))")
    assert "no-preference" not in page.evaluate(_SVG)
    assert not page.is_visible(".replay")
    assert not page.is_visible(".controls")


def test_still_hash_shows_the_end_frame(page: Page, url: str) -> None:
    page.goto(url.split("#", maxsplit=1)[0] + "#still")
    assert "no-preference" not in page.evaluate(_SVG)


@pytest.mark.parametrize("width", [1280, 700])
def test_tile_crops_do_not_wrap(page: Page, width: int) -> None:
    page.set_viewport_size({"width": width, "height": 900})
    rows = page.evaluate(
        """Array.from(document.querySelectorAll('.tile .group')).map(g =>
            Array.from(g.querySelectorAll('.px')).map(p => Math.round(p.getBoundingClientRect().bottom)))"""
    )
    assert rows
    for bottoms in rows:
        assert len(set(bottoms)) == 1, bottoms
    tiles = page.evaluate(
        "Array.from(document.querySelectorAll('.tile')).every(t => t.scrollWidth <= t.clientWidth + 1)"
    )
    assert tiles


def test_loop_switch_replays_on_a_timer_and_stops(page: Page) -> None:
    loop = page.locator(".anim-cell .loop").first
    assert loop.get_attribute("aria-pressed") == "false"
    assert loop.inner_text().strip()
    before = page.evaluate(_SRC)
    loop.focus()
    page.keyboard.press("Enter")
    assert loop.get_attribute("aria-pressed") == "true"
    after_start = page.evaluate(_SRC)
    assert after_start != before
    page.wait_for_function(f"{_SRC} !== {after_start!r}", timeout=8000)  # the timer replays it
    page.keyboard.press("Enter")
    assert loop.get_attribute("aria-pressed") == "false"
    stopped = page.evaluate(_SRC)
    page.wait_for_timeout(1500)
    assert page.evaluate(_SRC) == stopped
