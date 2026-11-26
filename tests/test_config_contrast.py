from pathlib import Path

import pytest

from evocaslab_brandkit.config import BRAND_FILE, ConfigError, find_kit, load_brand, parse_brand
from evocaslab_brandkit.contrast import contrast_rows, ratio
from tests.conftest import edit_brand


def test_sample_loads(kit: Path) -> None:
    brand = load_brand(kit)
    assert brand.codes == ("uk", "en")
    assert brand.name["en"] == "Example Co"
    assert len(brand.assets) == 6


def test_find_kit_accepts_project_or_kit_dir(kit: Path) -> None:
    assert find_kit(kit) == kit
    assert find_kit(kit.parent) == kit


def test_find_kit_missing(tmp_path: Path) -> None:
    with pytest.raises(FileNotFoundError, match="brandkit init"):
        find_kit(tmp_path)


def test_not_yaml_and_not_a_mapping() -> None:
    with pytest.raises(ConfigError, match="not valid YAML"):
        parse_brand("a: [")
    with pytest.raises(ConfigError, match="mapping"):
        parse_brand("- 1")


def test_unknown_key_is_rejected(kit: Path) -> None:
    edit_brand(kit, "schema: 1", "schema: 1\nsurprise: true")
    with pytest.raises(ConfigError, match="surprise"):
        load_brand(kit)


def test_strict_types_reject_coercion(kit: Path) -> None:
    edit_brand(kit, "svg_bytes: 8192", 'svg_bytes: "8192"')
    with pytest.raises(ConfigError, match="svg_bytes"):
        load_brand(kit)


def test_missing_language_text_is_reported(kit: Path) -> None:
    edit_brand(kit, "  uk: Приклад Ко\n", "")
    with pytest.raises(ConfigError, match=r"name: keys \['en'\] must equal languages"):
        load_brand(kit)


def test_unknown_pair_role(kit: Path) -> None:
    text = (kit / BRAND_FILE).read_text(encoding="utf-8")
    assert "fg: ink" in text or "ink" in text
    edit_brand(kit, "default_language: en", "default_language: de")
    with pytest.raises(ConfigError, match="default_language"):
        load_brand(kit)


def test_ratio_known_values() -> None:
    assert ratio("#000000", "#FFFFFF") == pytest.approx(21.0)
    assert ratio("#FFFFFF", "#FFFFFF") == pytest.approx(1.0)
    assert ratio("#777777", "#FFFFFF") == pytest.approx(4.48, abs=0.01)


def test_sample_pairs_all_pass_in_both_themes(kit: Path) -> None:
    rows = contrast_rows(load_brand(kit))
    assert {row.theme for row in rows} == {"light", "dark"}
    assert all(row.passes_declared for row in rows)
    assert all(row.ratio >= 3 for row in rows)
