"""`legal:` in brand.yaml: owner, artwork licence, trademark notice; the `check` findings, the REUSE snippet, the book."""

import tomllib
from pathlib import Path

import pytest
from typer.testing import CliRunner

from evocaslab_brandkit.build import build
from evocaslab_brandkit.check import run_check
from evocaslab_brandkit.cli import app
from evocaslab_brandkit.config import BRAND_FILE, ConfigError, load_brand
from evocaslab_brandkit.legal import REUSE_FILE
from evocaslab_brandkit.preview import render_preview
from tests.conftest import edit_brand

runner = CliRunner()


def codes(kit: Path) -> list[str]:
    return [f.code for f in run_check(kit).findings]


def strip_legal(kit: Path) -> None:
    path = kit / BRAND_FILE
    text = path.read_text(encoding="utf-8")
    path.write_text(
        text[: text.index("# Who owns the marks")] + text[text.index("# Optional brand-book") :], "utf-8"
    )


def test_sample_kit_has_a_legal_block_and_passes_strict(kit: Path) -> None:
    brand = load_brand(kit)
    assert brand.legal is not None
    assert brand.legal.artwork_license == "LicenseRef-All-Rights-Reserved"
    build(kit, brand)
    assert "licence-missing" not in codes(kit)
    assert runner.invoke(app, ["check", str(kit), "--strict"]).exit_code == 0


def test_kit_without_legal_fails_strict_only(kit: Path) -> None:
    strip_legal(kit)
    build(kit, load_brand(kit))
    assert "licence-missing" in codes(kit)
    assert runner.invoke(app, ["check", str(kit)]).exit_code == 0
    assert runner.invoke(app, ["check", str(kit), "--strict"]).exit_code == 1


def test_licence_ref_without_its_text_is_an_error(kit: Path) -> None:
    (kit / "legal/all-rights-reserved.txt").unlink()
    assert [f.code for f in run_check(kit).errors] == ["licence-text-missing"]


def test_spdx_licence_needs_no_text_file(kit: Path) -> None:
    edit_brand(
        kit, "LicenseRef-All-Rights-Reserved\n  license_file: legal/all-rights-reserved.txt", "CC-BY-4.0"
    )
    assert not run_check(kit).errors


def test_per_asset_override_and_its_text(kit: Path) -> None:
    edit_brand(
        kit, "  trademark:\n", "  assets:\n    mark: {artwork_license: LicenseRef-Mark}\n  trademark:\n"
    )
    assert [f.where for f in run_check(kit).errors] == ["legal.assets.mark"]
    edit_brand(kit, "LicenseRef-Mark}", "LicenseRef-Mark, license_file: legal/all-rights-reserved.txt}")
    assert not run_check(kit).errors


def test_unknown_asset_override_and_trademark_languages_are_rejected(kit: Path) -> None:
    edit_brand(kit, "  trademark:\n", "  assets:\n    nope: {artwork_license: MIT}\n  trademark:\n")
    with pytest.raises(ConfigError, match="unknown asset 'nope'"):
        load_brand(kit)
    edit_brand(kit, "  assets:\n    nope: {artwork_license: MIT}\n", "")
    edit_brand(kit, '    uk: "Example Co і знак', '    xx: "Example Co і знак')
    with pytest.raises(ConfigError, match=r"legal\.trademark"):
        load_brand(kit)


def test_build_writes_a_valid_reuse_snippet(kit: Path) -> None:
    build(kit, load_brand(kit))
    text = (kit / REUSE_FILE).read_text(encoding="utf-8")
    parsed = tomllib.loads("version = 1\n" + text)
    paths = [p for a in parsed["annotations"] for p in a["path"]]
    assert "brand/generated/**" in paths
    assert "brand/masters/mark.svg" in paths
    assert {a["SPDX-License-Identifier"] for a in parsed["annotations"]} == {"LicenseRef-All-Rights-Reserved"}
    assert {a["SPDX-FileCopyrightText"] for a in parsed["annotations"]} == {"Example Co"}
    again = build(kit, load_brand(kit))
    assert REUSE_FILE not in again.written


def test_no_snippet_without_legal(kit: Path) -> None:
    strip_legal(kit)
    build(kit, load_brand(kit))
    assert not (kit / REUSE_FILE).exists()


def test_book_shows_the_notice_in_both_languages(kit: Path) -> None:
    html = render_preview(kit, load_brand(kit))
    assert "Use of the name and logo" in html
    assert "Використання назви та логотипа" in html
    assert "are trademarks of Example Co" in html
    assert "є торговельними марками" in html
