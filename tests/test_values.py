"""The optional `values` list: 3-5 items (a product kit: 1-5 of its own), optional costs, after mission and vision."""

import shutil
from pathlib import Path

import pytest
import yaml
from typer.testing import CliRunner

from brandforge.build import build
from brandforge.cli import app
from brandforge.config import BRAND_FILE, ConfigError, load_brand, parse_brand
from brandforge.exporters.design_md import _overview  # pyright: ignore[reportPrivateUsage]
from brandforge.preview import render_preview
from brandforge.scaffold import init_kit

SAMPLE = Path(__file__).parent / "golden" / "sample-kit" / BRAND_FILE


def _document(count: int) -> dict[str, object]:
    document = yaml.safe_load(SAMPLE.read_text(encoding="utf-8"))
    codes = [language["code"] for language in document["languages"]]
    document["values"] = [
        {key: {code: f"{key}-{index}-{code}" for code in codes} for key in ("word", "line", "behaviour")}
        for index in range(count)
    ]
    return document


def _text(document: dict[str, object]) -> str:
    return yaml.safe_dump(document, allow_unicode=True, sort_keys=False)


@pytest.mark.parametrize("count", [3, 5])
def test_three_to_five_values_load(count: int) -> None:
    brand = parse_brand(_text(_document(count)), SAMPLE)
    assert len(brand.values or []) == count
    assert sum(line.startswith("- **word-") for line in _overview(brand)) == count


@pytest.mark.parametrize("count", [1, 2, 6])
def test_other_counts_are_refused(count: int) -> None:
    with pytest.raises(ConfigError, match="values"):
        parse_brand(_text(_document(count)), SAMPLE)


def test_the_book_shows_mission_vision_values_in_order(kit: Path) -> None:
    brand = parse_brand(_text(_document(3)), kit / BRAND_FILE)
    html = render_preview(kit, brand)
    positions = [html.index(part) for part in (brand.mission["en"], brand.vision["en"], "word-0-en")]
    assert positions == sorted(positions)


@pytest.mark.parametrize("count", [0, 3])
def test_strict_check_passes_with_and_without_values(kit: Path, count: int) -> None:
    if count:
        (kit / BRAND_FILE).write_text(_text(_document(count)), encoding="utf-8")
    build(kit, load_brand(kit))
    assert CliRunner().invoke(app, ["check", str(kit), "--strict"]).exit_code == 0


def test_missing_language_is_refused() -> None:
    document = _document(3)
    document["values"][0]["line"] = {"en": "only one"}  # pyright: ignore[reportIndexIssue]
    with pytest.raises(ConfigError, match=r"values\[0\]\.line"):
        parse_brand(_text(document), SAMPLE)


def _values(count: int, prefix: str) -> list[dict[str, dict[str, str]]]:
    return [
        {
            key: {"en": f"{prefix}-{key}-{i}", "uk": f"{prefix}-{key}-{i}-uk"}
            for key in ("word", "line", "behaviour")
        }
        for i in range(count)
    ]


def _family_and_product(tmp_path: Path, own: int) -> Path:
    init_kit(tmp_path)
    family = tmp_path / "family"
    shutil.move(tmp_path / "brand", family)
    document = yaml.safe_load((family / BRAND_FILE).read_text(encoding="utf-8"))
    document["values"] = _values(3, "family")
    (family / BRAND_FILE).write_text(_text(document), encoding="utf-8")
    product = tmp_path / "product"
    product.mkdir()
    body: dict[str, object] = {
        "schema": 1,
        "name": {"en": "Example App", "uk": "Приклад"},
        "extends": "../family/brand.yaml",
    }
    if own:
        body["values"] = _values(own, "own")
    (product / BRAND_FILE).write_text(_text(body), encoding="utf-8")
    return product


@pytest.mark.parametrize("own", [1, 5])
def test_a_product_kit_lists_one_to_five_of_its_own(tmp_path: Path, own: int) -> None:
    brand = load_brand(_family_and_product(tmp_path, own))
    assert [value.word["en"] for value in brand.values or []] == [f"own-word-{i}" for i in range(own)]


def test_the_family_values_are_implied_never_copied(tmp_path: Path) -> None:
    product = _family_and_product(tmp_path, 0)
    brand = load_brand(product)
    assert brand.values is None
    html = render_preview(product, brand)
    assert "family-word" not in html
    assert 'href="../family/brand.yaml"' in html


def test_a_product_kit_still_refuses_six(tmp_path: Path) -> None:
    with pytest.raises(ConfigError, match="values"):
        load_brand(_family_and_product(tmp_path, 6))


def test_a_value_may_carry_costs_and_the_book_shows_them(kit: Path) -> None:
    document = _document(3)
    document["values"][1]["costs"] = {"en": "speed-en", "uk": "speed-uk"}  # pyright: ignore[reportIndexIssue]
    brand = parse_brand(_text(document), kit / BRAND_FILE)
    assert "speed-en" in render_preview(kit, brand)
    assert "Costs: speed-en" in "\n".join(_overview(brand))
    del document["values"][1]["costs"]["uk"]  # pyright: ignore[reportIndexIssue]
    with pytest.raises(ConfigError, match=r"values\[1\]\.costs"):
        parse_brand(_text(document), kit / BRAND_FILE)


def test_strict_check_passes_a_product_kit_with_one_value(tmp_path: Path) -> None:
    product = _family_and_product(tmp_path, 1)
    build(product, load_brand(product))
    assert CliRunner().invoke(app, ["check", str(product), "--strict"]).exit_code == 0
