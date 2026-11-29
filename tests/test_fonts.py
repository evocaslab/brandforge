"""Self-hosted fonts: `@font-face` in tokens.css/json, embedding in the preview, and the `check` findings."""

# pyright: reportUnknownMemberType=false
# (fontTools is untyped: the test font builder calls it without annotations.)

import json
from pathlib import Path

import pytest
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from typer.testing import CliRunner

from brandforge.build import build
from brandforge.check import run_check
from brandforge.cli import app
from brandforge.config import ConfigError, load_brand
from brandforge.fonts import DEFAULT_REQUIRED_CHARS, parse_ranges
from brandforge.preview import render_fragment, render_preview
from tests.conftest import edit_brand, strip_sample_font
from tests.dtcg import validate

runner = CliRunner()
SANS_NOTE = "note: Latin, Latin-1 and Cyrillic (self-host the files)."
FULL = DEFAULT_REQUIRED_CHARS
FILES_YAML = """
    license_file: fonts/OFL.txt
    files:
      - path: fonts/Sans-Regular.woff2
        weight: 400
      - path: fonts/Sans-Bold.woff2
        weight: 700
        style: italic
        unicode_range: "U+0000-00FF, U+0131, U+04??"
"""


def make_font(path: Path, chars: str, *, flavor: str | None = "woff2") -> None:
    """A tiny font whose cmap covers exactly `chars` (empty glyphs), written as woff2 by default."""
    names = [".notdef"] + [f"g{ord(c):04x}" for c in dict.fromkeys(chars)]
    builder = FontBuilder(1000, isTTF=True)
    builder.setupGlyphOrder(names)
    builder.setupCharacterMap({ord(c): f"g{ord(c):04x}" for c in chars})
    pen = TTGlyphPen(None)
    glyph = pen.glyph()
    builder.setupGlyf(dict.fromkeys(names, glyph))
    builder.setupHorizontalMetrics(dict.fromkeys(names, (500, 0)))
    builder.setupHorizontalHeader(ascent=800, descent=-200)
    builder.setupNameTable({"familyName": "Test Sans", "styleName": "Regular"})
    builder.setupOS2()
    builder.setupPost()
    builder.font.flavor = flavor
    path.parent.mkdir(parents=True, exist_ok=True)
    builder.save(path)


@pytest.fixture
def kit(kit: Path) -> Path:
    """The sample kit without its own font file, so each test declares the files it needs."""
    strip_sample_font(kit)
    return kit


@pytest.fixture
def font_kit(kit: Path) -> Path:
    """The sample kit with two woff2 files and a licence on the `sans` role; every file covers the default set."""
    make_font(kit / "fonts/Sans-Regular.woff2", FULL)
    make_font(kit / "fonts/Sans-Bold.woff2", FULL)
    (kit / "fonts/OFL.txt").write_text("SIL Open Font License 1.1\n", encoding="utf-8")
    edit_brand(kit, SANS_NOTE, SANS_NOTE + FILES_YAML.rstrip("\n"))
    return kit


def codes(kit: Path) -> list[str]:
    return [f.code for f in run_check(kit).findings]


# --- config ------------------------------------------------------------------------------------------------


def test_font_paths_must_stay_inside_the_kit(kit: Path) -> None:
    edit_brand(kit, SANS_NOTE, SANS_NOTE + "\n    files:\n      - path: ../outside.woff2")
    with pytest.raises(ConfigError, match="relative to the kit"):
        load_brand(kit)


def test_unicode_range_is_validated(kit: Path) -> None:
    edit_brand(kit, SANS_NOTE, SANS_NOTE + '\n    files:\n      - {path: a.woff2, unicode_range: "latin"}')
    with pytest.raises(ConfigError):
        load_brand(kit)


def test_parse_ranges() -> None:
    assert parse_ranges("U+0041-005A, U+0131, U+04??") == [(0x41, 0x5A), (0x131, 0x131), (0x400, 0x4FF)]


# --- build -------------------------------------------------------------------------------------------------


def test_build_writes_font_face_rules(font_kit: Path) -> None:
    build(font_kit, load_brand(font_kit))
    css = (font_kit / "generated/tokens.css").read_text(encoding="utf-8")
    assert css.count("@font-face") == 2
    assert 'src: url("../fonts/Sans-Regular.woff2") format("woff2");' in css
    assert "font-display: swap;" in css
    assert "font-style: italic;" in css
    assert "font-weight: 700;" in css
    assert "unicode-range: U+0000-00FF, U+0131, U+04??;" in css
    assert css.index("@font-face") < css.index(":root {")


def test_build_writes_fonts_into_tokens_json(font_kit: Path) -> None:
    build(font_kit, load_brand(font_kit))
    document = json.loads((font_kit / "generated/tokens.json").read_text(encoding="utf-8"))
    assert validate(document) == []
    token = document["fonts"]["sans"]
    assert token["$type"] == "fontFamily"
    sans = token["$extensions"]["dev.brandforge"]
    assert token["$value"] == [sans["family"]] == ["Inter"]
    assert sans["licenseFile"] == "fonts/OFL.txt"
    assert sans["files"][0] == {
        "path": "fonts/Sans-Regular.woff2",
        "url": "../fonts/Sans-Regular.woff2",
        "weight": 400,
        "style": "normal",
    }
    assert sans["files"][1]["unicodeRange"] == "U+0000-00FF, U+0131, U+04??"
    assert "mono" not in document["fonts"]


def test_build_without_font_files_is_unchanged(kit: Path) -> None:
    build(kit, load_brand(kit))
    assert "@font-face" not in (kit / "generated/tokens.css").read_text(encoding="utf-8")
    assert "fonts" not in json.loads((kit / "generated/tokens.json").read_text(encoding="utf-8"))


def test_build_with_fonts_is_idempotent_and_not_stale(font_kit: Path) -> None:
    build(font_kit, load_brand(font_kit))
    assert not build(font_kit, load_brand(font_kit)).written
    assert "not-built" not in codes(font_kit)
    assert "stale" not in " ".join(codes(font_kit))


# --- preview -----------------------------------------------------------------------------------------------


def test_preview_embeds_fonts_as_data_uris(font_kit: Path) -> None:
    html = render_preview(font_kit, load_brand(font_kit))
    assert html.count("@font-face") == 2
    assert "data:font/woff2;base64," in html
    assert "../fonts/" not in html
    assert "Font files embedded in this page as base64 (no network): 2 files," in html
    assert "KB" in html


def test_preview_fragment_embeds_fonts_too(font_kit: Path) -> None:
    html = render_fragment(font_kit, load_brand(font_kit), lang_attr="lang", theme_attr="data-theme")
    assert "@font-face{" in html
    assert "data:font/woff2;base64," in html


def test_preview_cli_reports_embedded_size(font_kit: Path) -> None:
    result = runner.invoke(app, ["preview", str(font_kit.parent)])
    assert result.exit_code == 0, result.output
    assert "fonts embedded as base64: 2 files," in result.output


def test_preview_without_fonts_has_no_font_note(kit: Path) -> None:
    html = render_preview(kit, load_brand(kit))
    assert "@font-face" not in html
    assert "embedded in this page" not in html


def test_preview_skips_a_missing_font_file(font_kit: Path) -> None:
    (font_kit / "fonts/Sans-Bold.woff2").unlink()
    html = render_preview(font_kit, load_brand(font_kit))
    assert html.count("@font-face") == 1
    assert "1 file," in html


# --- check -------------------------------------------------------------------------------------------------


def test_check_clean_with_complete_fonts(font_kit: Path) -> None:
    assert not [c for c in codes(font_kit) if c.startswith("font-")]


def test_check_reports_a_missing_file(font_kit: Path) -> None:
    (font_kit / "fonts/Sans-Bold.woff2").unlink()
    report = run_check(font_kit)
    found = [f for f in report.errors if f.code == "font-file-missing"]
    assert [f.where for f in found] == ["fonts/Sans-Bold.woff2"]


def test_check_reports_a_non_woff2_file(font_kit: Path) -> None:
    make_font(
        font_kit / "fonts/Sans-Regular.woff2", FULL, flavor=None
    )  # a plain TrueType file under a .woff2 name
    assert "font-not-woff2" in codes(font_kit)
    other = font_kit / "fonts/Sans-Bold.woff2"
    other.unlink()
    make_font(font_kit / "fonts/Sans-Bold.ttf", FULL, flavor=None)
    edit_brand(font_kit, "fonts/Sans-Bold.woff2", "fonts/Sans-Bold.ttf")
    assert [f.where for f in run_check(font_kit).errors if f.code == "font-not-woff2"] == [
        "fonts/Sans-Regular.woff2",
        "fonts/Sans-Bold.ttf",
    ]


def test_check_requires_the_licence_file_for_ofl(font_kit: Path) -> None:
    (font_kit / "fonts/OFL.txt").unlink()
    assert "font-license-missing" in codes(font_kit)
    edit_brand(font_kit, "    license_file: fonts/OFL.txt\n", "")
    assert "font-license-missing" in codes(font_kit)


def test_check_licence_file_not_needed_for_other_licences(font_kit: Path) -> None:
    edit_brand(font_kit, "license: OFL-1.1", "license: Proprietary")
    (font_kit / "fonts/OFL.txt").unlink()
    assert "font-license-missing" not in codes(font_kit)


def test_check_reports_missing_glyphs_per_file(font_kit: Path) -> None:
    make_font(font_kit / "fonts/Sans-Regular.woff2", FULL.replace("ґ", "").replace("’", ""))
    report = run_check(font_kit)
    found = [f for f in report.errors if f.code == "font-glyphs-missing"]
    assert len(found) == 1
    assert found[0].where == "fonts/Sans-Regular.woff2"
    assert "ґ (U+0491)" in found[0].message
    assert "’ (U+2019)" in found[0].message
    assert "ї" not in found[0].message


def test_check_glyphs_are_limited_to_the_unicode_range(font_kit: Path) -> None:
    # The bold file declares U+0000-00FF, U+0131, U+04??: it need not cover the apostrophe, but must cover Cyrillic.
    make_font(font_kit / "fonts/Sans-Bold.woff2", "".join(c for c in FULL if c != "’" and ord(c) < 0x500))
    assert "font-glyphs-missing" not in codes(font_kit)
    make_font(font_kit / "fonts/Sans-Bold.woff2", "".join(c for c in FULL if ord(c) < 0x400))
    report = run_check(font_kit)
    assert "font-glyphs-missing" in [f.code for f in report.errors]


def test_check_required_chars_are_configurable(font_kit: Path) -> None:
    make_font(font_kit / "fonts/Sans-Regular.woff2", "abc")
    make_font(font_kit / "fonts/Sans-Bold.woff2", "abc")
    edit_brand(font_kit, "fonts:\n", "required_chars: abc\nfonts:\n")
    assert "font-glyphs-missing" not in codes(font_kit)
    edit_brand(
        font_kit,
        "    license_file: fonts/OFL.txt\n",
        "    license_file: fonts/OFL.txt\n    required_chars: abcd\n",
    )
    assert "font-glyphs-missing" in codes(font_kit)


def test_check_reports_a_corrupt_font(font_kit: Path) -> None:
    (font_kit / "fonts/Sans-Regular.woff2").write_bytes(b"wOF2 not really a font")
    assert "font-unreadable" in codes(font_kit)
