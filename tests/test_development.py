"""The `development:` block: schema, check messages, the tab markup, print, a golden panel, and the `dev` helpers."""

import os
import re
from pathlib import Path

import pytest
import yaml
from typer.testing import CliRunner

from evocaslab_brandkit.check import run_check
from evocaslab_brandkit.cli import app
from evocaslab_brandkit.config import BRAND_FILE, ConfigError, load_brand, parse_brand
from evocaslab_brandkit.devtab import development_panel
from evocaslab_brandkit.preview import _Page, render_fragment, render_preview  # pyright: ignore[reportPrivateUsage]
from evocaslab_brandkit.schema import schema_problems
from tests.conftest import edit_brand

runner = CliRunner()
GOLDEN = Path(__file__).parent / "data" / "golden-dev-panel.html"

SVG_A = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><circle cx="32" cy="32" r="22" fill="#0F766E"/></svg>'
SVG_B = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect x="10" y="10" width="44" height="44" fill="#B45309"/></svg>'
SVG_SPIN = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><style>'
    "@keyframes s{to{transform:rotate(360deg)}}.p{animation:s 2s linear infinite}"
    '</style><rect class="p" x="10" y="10" width="44" height="44" fill="#0F766E"/></svg>'
)

DEVELOPMENT = """
development:
  items:
    - id: mark-tail
      title: {en: Mark tail curl, uk: Хвостик знака}
      kind: mark
      status: exploring
      pick: round
      variants:
        - {id: round, label: Round, author: Ana, date: "2026-11-20", path: dev/round.svg}
        - {id: square, label: Square, author: Bo, date: "2026-11-21", path: dev/square.svg}
        - {id: tints, label: Tints, author: Ana, date: "2026-11-22", colours: {teal: "#0F766E", amber: "#B45309"}}
      comments:
        - {id: c1, author: Bo, date: "2026-11-21", text: "Round reads better at 16 px."}
        - {id: c2, author: Ana, date: "2026-11-22", reply_to: c1, text: {en: "Agreed, keep round.", uk: "Згодна, лишаємо круглий."}}
"""


def _kit_with(kit: Path, block: str = DEVELOPMENT) -> Path:
    (kit / "dev").mkdir(exist_ok=True)
    (kit / "dev" / "round.svg").write_text(SVG_A, encoding="utf-8")
    (kit / "dev" / "square.svg").write_text(SVG_B, encoding="utf-8")
    path = kit / BRAND_FILE
    path.write_text(path.read_text(encoding="utf-8").rstrip("\n") + "\n" + block, encoding="utf-8")
    return kit


@pytest.fixture
def dev_kit(kit: Path) -> Path:
    return _kit_with(kit)


def _codes(kit: Path) -> list[str]:
    return [f.code for f in run_check(kit).errors]


# --- schema and check ---------------------------------------------------------------------------------------


def test_valid_block_passes_schema_and_check(dev_kit: Path) -> None:
    document = yaml.safe_load((dev_kit / BRAND_FILE).read_text(encoding="utf-8"))
    assert schema_problems(document) == []
    assert not run_check(dev_kit).errors


def test_dates_parsed_by_yaml_as_dates_are_accepted(kit: Path) -> None:
    _kit_with(kit, DEVELOPMENT.replace('"2026-11-20"', "2026-11-20"))
    assert load_brand(kit).development is not None


def test_unknown_status_is_a_schema_error(dev_kit: Path) -> None:
    edit_brand(dev_kit, "status: exploring", "status: maybe")
    messages = [f.message for f in run_check(dev_kit).errors]
    assert any(m.startswith("development.items.0.status: 'maybe' is not one of") for m in messages)


def test_unknown_kind_is_a_schema_error(dev_kit: Path) -> None:
    edit_brand(dev_kit, "kind: mark", "kind: sound")
    assert any(
        "development.items.0.kind: 'sound' is not one of" in f.message for f in run_check(dev_kit).errors
    )


def test_comment_without_a_date_fails(dev_kit: Path) -> None:
    edit_brand(dev_kit, '{id: c1, author: Bo, date: "2026-11-21", ', "{id: c1, author: Bo, ")
    messages = [f.message for f in run_check(dev_kit).errors]
    assert any("'date' is a required property" in m for m in messages)


def test_comment_text_is_capped(dev_kit: Path) -> None:
    edit_brand(dev_kit, "Round reads better at 16 px.", "x" * 2001)
    assert any(
        f.message.startswith("development.items.0.comments.0.text:") for f in run_check(dev_kit).errors
    )


def test_chosen_without_a_target_fails(dev_kit: Path) -> None:
    edit_brand(dev_kit, "status: exploring", "status: chosen")
    (error,) = [f for f in run_check(dev_kit).errors if f.code == "config-invalid"]
    assert "development.items.mark-tail: a chosen item must name the asset it became" in error.message


def test_chosen_names_a_known_asset(dev_kit: Path) -> None:
    edit_brand(dev_kit, "status: exploring", "status: chosen\n      became: nope")
    (error,) = [f for f in run_check(dev_kit).errors if f.code == "config-invalid"]
    assert "development.items.mark-tail.became: unknown asset 'nope'" in error.message
    edit_brand(dev_kit, "became: nope", "became: mark")
    assert not run_check(dev_kit).errors


def test_became_needs_a_chosen_item(dev_kit: Path) -> None:
    edit_brand(dev_kit, "pick: round", "pick: round\n      became: mark")
    assert any("only a chosen item" in f.message for f in run_check(dev_kit).errors)


def test_missing_variant_file_is_reported_with_its_place(dev_kit: Path) -> None:
    (dev_kit / "dev" / "square.svg").unlink()
    (finding,) = [f for f in run_check(dev_kit).errors if f.code == "dev-variant-missing"]
    assert finding.where == "development.items.mark-tail.variants.square"
    assert "dev/square.svg" in finding.message


def test_variant_path_must_stay_in_the_kit(dev_kit: Path) -> None:
    edit_brand(dev_kit, "path: dev/square.svg", "path: ../outside.svg")
    assert "dev-variant-path" in _codes(dev_kit)


def test_variant_needs_exactly_one_source(dev_kit: Path) -> None:
    edit_brand(dev_kit, "path: dev/square.svg}", "path: dev/square.svg, text: Square}")
    assert any("needs exactly one of path, colours, text" in f.message for f in run_check(dev_kit).errors)


def test_unknown_reply_target_and_pick_fail(dev_kit: Path) -> None:
    edit_brand(dev_kit, "reply_to: c1", "reply_to: c9")
    edit_brand(dev_kit, "pick: round", "pick: oval")
    messages = " ".join(f.message for f in run_check(dev_kit).errors)
    assert "reply_to: unknown comment 'c9'" in messages
    assert "pick: unknown variant 'oval'" in messages


def test_localized_comment_keys_must_equal_languages(dev_kit: Path) -> None:
    edit_brand(dev_kit, ', uk: "Згодна, лишаємо круглий."}', "}")
    assert any("text: keys ['en'] must equal languages" in f.message for f in run_check(dev_kit).errors)


def test_unguarded_animated_variant_is_an_error(dev_kit: Path) -> None:
    (dev_kit / "dev" / "square.svg").write_text(SVG_SPIN, encoding="utf-8")
    (finding,) = [f for f in run_check(dev_kit).errors if f.code == "reduced-motion-missing"]
    assert finding.where.endswith("variants.square")


def test_brand_without_development_still_parses(kit: Path) -> None:
    assert load_brand(kit).development is None
    with pytest.raises(ConfigError):
        parse_brand((kit / BRAND_FILE).read_text(encoding="utf-8") + "\ndevelopment:\n  items: []\n")


# --- the tab markup -----------------------------------------------------------------------------------------


def _html(kit: Path) -> str:
    return render_preview(kit, load_brand(kit))


def test_no_development_means_no_tabs(kit: Path) -> None:
    html = _html(kit)
    assert 'role="tablist"' not in html
    assert 'id="panel-dev"' not in html


def test_tab_markup_is_an_accessible_tablist(dev_kit: Path) -> None:
    html = _html(dev_kit)
    assert html.count('role="tablist"') == 1
    tabs = re.findall(r"<button[^>]*role=\"tab\"[^>]*>", html)
    assert len(tabs) == 2
    assert [t.count('tabindex="0"') for t in tabs] == [1, 0]  # one tab stop, roving
    assert [('aria-selected="true"' in t) for t in tabs] == [True, False]
    for tab in tabs:
        panel = re.search(r'aria-controls="([^"]+)"', tab)
        assert panel is not None
        assert f'id="{panel.group(1)}"' in html
        assert 'role="tabpanel"' in html
    assert 'aria-labelledby="tab-dev"' in html
    assert 'aria-labelledby="tab-brand"' in html
    assert (
        "<noscript><style>#panel-dev{display:block!important}" in html
    )  # without script both panels are readable


def test_client_book_hides_the_tab_unless_asked(dev_kit: Path) -> None:
    edit_brand(dev_kit, "book:\n", "book:\n  audience: client\n")
    assert 'id="panel-dev"' not in _html(dev_kit)
    assert "development" not in render_fragment(dev_kit, load_brand(dev_kit))
    edit_brand(dev_kit, "audience: client\n", "audience: client\n  show_development: true\n")
    assert 'id="panel-dev"' in _html(dev_kit)


def test_variants_sit_on_light_and_dark_and_the_pick_is_marked(dev_kit: Path) -> None:
    html = _html(dev_kit)
    assert html.count('class="dv-variant is-picked"') == 1
    assert html.count('class="dv-variant"') == 2
    assert html.count("dv-panel dv-light") == 3
    assert html.count("dv-panel dv-dark") == 3
    assert html.count('<li id="dc-') == 2
    assert 'class="dv-comment is-reply"' in html
    assert "Згодна, лишаємо круглий." in html  # the language switch applies to comments


def test_script_knows_the_dev_tab_only_when_there_is_one(kit: Path) -> None:
    assert "var HAS_DEV = false;" in _html(kit)
    _kit_with(kit)
    html = _html(kit)
    assert "var HAS_DEV = true;" in html
    assert "__DEV__" not in html


def test_markup_is_not_escaped_wrongly(dev_kit: Path) -> None:
    edit_brand(dev_kit, "Round reads better at 16 px.", "<script>alert(1)</script> & more")
    html = _html(dev_kit)
    assert "<script>alert(1)</script>" not in html
    assert "&lt;script&gt;alert(1)&lt;/script&gt; &amp; more" in html


def test_page_is_deterministic(dev_kit: Path) -> None:
    assert _html(dev_kit) == _html(dev_kit)


def test_golden_panel_with_three_variants_and_two_comments(dev_kit: Path) -> None:
    panel = development_panel(_Page(load_brand(dev_kit)), dev_kit)
    if os.environ.get("BRANDKIT_UPDATE_GOLDEN"):
        GOLDEN.write_text(panel + "\n", encoding="utf-8")
    assert panel + "\n" == GOLDEN.read_text(encoding="utf-8"), "BRANDKIT_UPDATE_GOLDEN=1 uv run pytest"


# --- the dev helpers ----------------------------------------------------------------------------------------


def _run(kit: Path, *args: str) -> tuple[int, str]:
    result = runner.invoke(app, ["dev", *args[:1], str(kit), *args[1:]])
    return result.exit_code, result.output


def test_helpers_build_a_block_from_nothing_and_keep_the_rest_of_the_file(kit: Path) -> None:
    before = (kit / BRAND_FILE).read_text(encoding="utf-8")
    assert _run(kit, "add-item", "wordmark", "--kind", "name", "--title", "Wordmark case")[0] == 0
    code, out = _run(
        kit, "add-variant", "wordmark", "lower", "--label", "lower", "--author", "Ana", "--text", "example"
    )
    assert code == 0, out
    code, out = _run(
        kit, "comment", "wordmark", "--author", "Bo", "--text", "Looks calm.", "--date", "2026-11-24"
    )
    assert (code, "c1" in out) == (0, True)
    code, out = _run(kit, "comment", "wordmark", "--author", "Ana", "--text", "Yes.", "--reply-to", "c1")
    assert (code, "c2" in out) == (0, True)
    text = (kit / BRAND_FILE).read_text(encoding="utf-8")
    assert text.startswith(before.rstrip("\n"))  # everything above the block is byte for byte the same
    brand = load_brand(kit)
    assert brand.development is not None
    (item,) = brand.development.items
    assert [c.id for c in item.comments] == ["c1", "c2"]
    assert item.comments[1].reply_to == "c1"
    assert list(item.title) == ["uk", "en"]
    assert not run_check(kit).errors


def test_helpers_keep_order_and_the_following_keys(dev_kit: Path) -> None:
    path = dev_kit / BRAND_FILE
    path.write_text(
        path.read_text(encoding="utf-8") + "\n# the tail\ncvd:\n  min_delta_e: 12\n", encoding="utf-8"
    )
    assert (
        _run(
            dev_kit,
            "add-variant",
            "mark-tail",
            "oval",
            "--label",
            "Oval",
            "--author",
            "Cy",
            "--path",
            "dev/round.svg",
            "--pick",
        )[0]
        == 0
    )
    text = path.read_text(encoding="utf-8")
    assert text.endswith("\n# the tail\ncvd:\n  min_delta_e: 12\n")
    assert (
        text.index("id: round") < text.index("id: square") < text.index("id: tints") < text.index("id: oval")
    )
    assert load_brand(dev_kit).development.items[0].pick == "oval"  # pyright: ignore[reportOptionalMemberAccess]


def test_helpers_are_idempotent_in_shape_and_reject_duplicates(dev_kit: Path) -> None:
    args = ("add-variant", "mark-tail", "round", "--label", "R", "--author", "A", "--text", "x")
    code, out = _run(dev_kit, *args)
    assert code == 1
    assert "already exists" in out


def test_set_status_chosen_needs_a_target_and_writes_nothing_on_error(dev_kit: Path) -> None:
    before = (dev_kit / BRAND_FILE).read_text(encoding="utf-8")
    code, out = _run(dev_kit, "set-status", "mark-tail", "chosen")
    assert code == 1
    assert "must name the asset it became" in out
    assert (dev_kit / BRAND_FILE).read_text(encoding="utf-8") == before
    assert _run(dev_kit, "set-status", "mark-tail", "chosen", "--became", "mark")[0] == 0
    assert load_brand(dev_kit).development.items[0].became == "mark"  # pyright: ignore[reportOptionalMemberAccess]
    assert _run(dev_kit, "set-status", "mark-tail", "rejected")[0] == 0
    assert load_brand(dev_kit).development.items[0].became is None  # pyright: ignore[reportOptionalMemberAccess]


def test_helper_errors_name_the_problem(dev_kit: Path) -> None:
    code, out = _run(dev_kit, "comment", "nope", "--author", "A", "--text", "t")
    assert code == 1
    assert "no development item 'nope'" in out
    code, out = _run(dev_kit, "add-variant", "mark-tail", "z", "--label", "Z", "--author", "A")
    assert code == 2
    assert "exactly one of" in out
    code, out = _run(
        dev_kit, "add-variant", "mark-tail", "z", "--label", "Z", "--author", "A", "--colours", "teal=#12"
    )
    assert code == 1
    assert "variants.3.colours" in out
