# pyright: reportUnknownMemberType=false, reportUnknownVariableType=false, reportUnknownArgumentType=false
"""Real-browser checks of the "Explorations" tab: keyboard, hash, filters, print. Skipped without a browser."""

import functools
import http.server
import threading
from collections.abc import Iterator

import pytest
from playwright.sync_api import Page, sync_playwright
from typer.testing import CliRunner

from evocaslab_brandkit.cli import app
from tests.test_browser import CHROME, _Quiet  # pyright: ignore[reportPrivateUsage]
from tests.test_development import _kit_with  # pyright: ignore[reportPrivateUsage]

pytestmark = pytest.mark.skipif(CHROME is None, reason="no chrome-headless-shell (run `playwright install`)")


@pytest.fixture(scope="module")
def url(tmp_path_factory: pytest.TempPathFactory) -> Iterator[str]:
    root = tmp_path_factory.mktemp("devsite")
    assert CliRunner().invoke(app, ["init", str(root)]).exit_code == 0
    kit = _kit_with(root / "brand")
    out = root / "index.html"
    assert CliRunner().invoke(app, ["preview", str(kit), "--out", str(out)]).exit_code == 0
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(_Quiet, directory=str(root)))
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
        tab = browser.new_context(viewport={"width": 1280, "height": 900}).new_page()
        tab.goto(url)
        yield tab
        browser.close()


def test_brand_tab_is_shown_first_and_dev_is_hidden(page: Page) -> None:
    assert page.is_visible("#panel-brand")
    assert not page.is_visible("#panel-dev")
    assert page.get_attribute("#tab-brand", "aria-selected") == "true"
    assert page.get_attribute("#tab-dev", "tabindex") == "-1"


def test_arrow_keys_home_and_end_move_between_tabs(page: Page) -> None:
    page.focus("#tab-brand")
    page.keyboard.press("ArrowRight")
    assert page.is_visible("#panel-dev")
    assert not page.is_visible("#panel-brand")
    assert page.evaluate("document.activeElement.id") == "tab-dev"
    assert page.get_attribute("#tab-dev", "aria-selected") == "true"
    assert page.get_attribute("#tab-dev", "tabindex") == "0"
    assert page.evaluate("location.hash").endswith(",dev")
    page.keyboard.press("ArrowRight")  # wraps
    assert page.evaluate("document.activeElement.id") == "tab-brand"
    page.keyboard.press("End")
    assert page.evaluate("document.activeElement.id") == "tab-dev"
    page.keyboard.press("Home")
    assert page.evaluate("document.activeElement.id") == "tab-brand"


def test_hash_opens_the_dev_tab(page: Page, url: str) -> None:
    page.goto(url + "#dev")
    page.reload()
    assert page.is_visible("#panel-dev")
    assert page.get_attribute("#tab-dev", "aria-selected") == "true"


def test_filters_narrow_the_items_and_the_counts(page: Page, url: str) -> None:
    page.goto(url + "#dev")
    page.reload()
    assert page.is_visible(".dv-filter")
    assert page.inner_text(".dv-n") == "1"
    page.click('.chip[data-filter="kind"][data-value="mark"]')
    assert page.get_attribute('.chip[data-value="mark"]', "aria-pressed") == "true"
    assert page.inner_text(".dv-n") == "1"
    page.click('.chip[data-filter="status"][data-value="exploring"]')
    assert page.inner_text(".dv-n") == "1"


def test_print_shows_only_the_brand_tab(page: Page, url: str) -> None:
    page.goto(url + "#dev")
    page.reload()
    page.emulate_media(media="print")
    assert not page.is_visible("#panel-dev")
    assert not page.is_visible(".tabs")
    assert page.is_visible("#panel-brand")


def test_language_switch_applies_to_the_dev_tab(page: Page, url: str) -> None:
    page.goto(url + "#light,uk,dev")
    page.reload()
    assert page.is_visible("#panel-dev .dv-text >> text=лишаємо круглий")
