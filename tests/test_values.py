"""The optional `values` list: 3-5 items in every language, shown after mission and vision."""

from pathlib import Path

import pytest
import yaml
from typer.testing import CliRunner

from brandforge.build import build
from brandforge.cli import app
from brandforge.config import BRAND_FILE, ConfigError, load_brand, parse_brand
from brandforge.exporters.design_md import _overview  # pyright: ignore[reportPrivateUsage]
from brandforge.preview import render_preview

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
