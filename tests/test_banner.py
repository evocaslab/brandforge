"""README banner, `readme-header.md` and social cards (B-261129-readme-banner)."""

import shutil
import struct
from pathlib import Path

from brandforge import banner
from brandforge.banner import (
    BANNER_DARK_FILE,
    BANNER_FILE,
    GITHUB,
    HEADER_FILE,
    SOCIAL_SIZES,
    Face,
    card_svg,
    contrast_rows,
    font_file,
    num,
    text_role,
)
from brandforge.build import build, plan
from brandforge.check import run_check
from brandforge.config import Brand, FontFile, load_brand
from tests.conftest import edit_brand, strip_sample_font

SAMPLE_FONT = "fonts/inter-semibold-subset.woff2"
PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"


def test_build_writes_banners_header_and_cards(kit: Path, brand: Brand, fake_resvg: Path) -> None:
    report = build(kit, brand, resvg_finder=lambda: str(fake_resvg))
    cards = {f"generated/png/social-{w}x{h}.png": (w, h) for w, h in SOCIAL_SIZES}
    assert {BANNER_FILE, BANNER_DARK_FILE, HEADER_FILE} | set(cards) <= set(report.written)
    for rel, size in cards.items():
        data = (kit / rel).read_bytes()
        assert data[:8] == PNG_SIGNATURE
        assert struct.unpack(">II", data[16:24]) == size
    again = build(kit, brand, resvg_finder=lambda: str(fake_resvg))
    assert again.written == []
    (kit / BANNER_FILE).write_text("<svg/>", encoding="utf-8")
    assert BANNER_FILE in build(kit, brand, dry=True, resvg_finder=lambda: str(fake_resvg)).stale


def test_banner_text_is_paths_in_role_colours(kit: Path, brand: Brand) -> None:
    texts = plan(kit, brand).texts
    light, dark = texts[BANNER_FILE], texts[BANNER_DARK_FILE]
    for svg in (light, dark):
        assert "<text" not in svg
        assert svg.count("<path ") == 2  # the name and the tagline
        assert 'aria-label="Example Co"' in svg
    assert '<path fill="#10231F"' in light
    assert '<path fill="#E6F0EE"' in dark
    assert "#0F766E" in light
    assert "#5EEAD4" in dark  # the mark in its dark colours
    assert "#0F766E" not in dark
    assert "<rect" not in light  # transparent


def test_readme_header_switches_on_colour_scheme(kit: Path, brand: Brand) -> None:
    header = plan(kit, brand).texts[HEADER_FILE]
    width = plan(kit, brand).texts[BANNER_FILE].split('width="', 1)[1].split('"', 1)[0]
    assert header == (
        "<picture>\n"
        '  <source media="(prefers-color-scheme: dark)" srcset="brand/generated/banner-dark.svg">\n'
        f'  <img alt="Example Co" src="brand/generated/banner.svg" width="{width}">\n'
        "</picture>\n"
    )


def test_cards_are_opaque_and_centred(kit: Path, brand: Brand) -> None:
    jobs = {job.path: job for job in plan(kit, brand).rasters}
    card = jobs["generated/png/social-1200x630.png"]
    assert (card.width, card.height) == (1200, 630)
    assert '<rect width="1200" height="630" fill="#FFFFFF"/>' in card.svg
    assert "<text" not in card.svg


def test_card_text_shrinks_to_fit(kit: Path) -> None:
    face = Face(kit / SAMPLE_FONT)
    long_name = "A very long brand name that would not fit"
    svg = card_svg(None, face, long_name, "", size=(1200, 630), background="#FFFFFF", colour="#000000")
    assert face.width(long_name, 630 * banner.CARD_NAME) > 1200
    assert svg.count("<path ") == 1
    assert "<svg x=" not in svg  # no mark


def test_banner_contrast_on_github_pages(kit: Path, brand: Brand) -> None:
    rows = contrast_rows(kit, brand)
    assert [(row.theme, row.bg_hex) for row in rows] == list(GITHUB.items())
    assert all(row.ratio >= 4.5 and row.passes_declared for row in rows)
    assert [row.fg_hex for row in rows] == ["#10231F", "#E6F0EE"]
    report = run_check(kit)
    assert {row.fg for row in report.contrast} >= {"banner ink"}
    assert "banner-contrast" not in [f.code for f in report.findings]


def test_low_contrast_banner_text_warns(kit: Path) -> None:
    edit_brand(kit, 'ink:        {light: "#10231F"', 'ink:        {light: "#AAAAAA"')
    codes = [f.code for f in run_check(kit).findings if f.severity == "warning"]
    assert "banner-contrast" in codes


def test_sample_kit_has_every_banner_glyph(kit: Path) -> None:
    assert "banner-glyph-missing" not in [f.code for f in run_check(kit).findings]


def test_a_tagline_glyph_outside_the_font_warns(kit: Path) -> None:
    brand = load_brand(kit)
    tagline = brand.tagline[brand.default_language]
    edit_brand(kit, tagline, tagline + " 漢 → 漢")
    found = [f for f in run_check(kit).findings if f.code == "banner-glyph-missing"]
    assert len(found) == 1
    assert found[0].severity == "warning"
    assert "'漢→'" in found[0].message


def test_without_a_font_the_banner_is_the_mark_only(kit: Path) -> None:
    strip_sample_font(kit)
    brand = load_brand(kit)
    texts = plan(kit, brand).texts
    assert "<path " not in texts[BANNER_FILE]
    assert 'width="96"' in texts[BANNER_FILE]
    assert contrast_rows(kit, brand) == []
    report = run_check(kit)
    assert "banner-no-font" in [f.code for f in report.findings]
    assert not [row for row in report.contrast if row.fg.startswith("banner")]


def test_text_role_falls_back_to_the_first_text_pair(brand: Brand) -> None:
    assert text_role(brand) == "ink"
    no_ink = brand.model_copy(update={"roles": {k: v for k, v in brand.roles.items() if k != "ink"}})
    assert text_role(no_ink) == "muted"  # the ink pairs are skipped, the next text pair is muted on paper
    bare = no_ink.model_copy(update={"pairs": []})
    assert text_role(bare) == "paper"


def test_font_file_prefers_sans_and_weight_600(kit: Path) -> None:
    for name in ("light.woff2", "bold.woff2"):
        shutil.copyfile(kit / SAMPLE_FONT, kit / "fonts" / name)
    edit_brand(
        kit,
        "      - {path: fonts/inter-semibold-subset.woff2, weight: 600}\n",
        "      - {path: fonts/light.woff2, weight: 300}\n"
        "      - {path: fonts/missing.woff2, weight: 600}\n"
        "      - {path: fonts/bold.woff2, weight: 700}\n",
    )
    assert font_file(kit, load_brand(kit)) == (kit / "fonts/bold.woff2").resolve()


def test_sample_body_text_has_a_regular_face(kit: Path, brand: Brand) -> None:
    css = plan(kit, brand).texts["generated/tokens.css"]
    assert (
        'font-weight: 400;\n  font-display: swap;\n  src: url("../fonts/inter-regular-subset.woff2")' in css
    )
    assert font_file(kit, brand) == (kit / SAMPLE_FONT).resolve()  # the banner still draws SemiBold


def testweight_distance_handles_ranges() -> None:
    assert banner.weight_distance(FontFile(path="a.woff2", weight=400)) == 200
    assert banner.weight_distance(FontFile(path="a.woff2", weight="100 900")) == 0
    assert banner.weight_distance(FontFile(path="a.woff2", weight="700 900")) == 100


def test_corrupt_font_falls_back_to_the_mark(kit: Path, brand: Brand) -> None:
    (kit / SAMPLE_FONT).write_bytes(b"wOF2 not a font")
    assert banner.load_face(kit, brand) is None


def test_kerning_tightens_pairs(kit: Path) -> None:
    face = Face(kit / SAMPLE_FONT)
    assert face.width("AV", 100) < face.width("A", 100) + face.width("V", 100)
    assert face.width("Ex", 100) == face.width("E", 100) + face.width("x", 100)


def test_cyrillic_name_is_drawn(kit: Path) -> None:
    edit_brand(kit, "default_language: en", "default_language: uk")
    svg = plan(kit, load_brand(kit)).texts[BANNER_FILE]
    assert 'aria-label="Приклад Ко"' in svg
    assert svg.count("<path ") == 2


def test_numbers_are_stable() -> None:
    assert [num(v) for v in (1.5, 2.0, -0.001, 3.14159, -2.5)] == ["1.5", "2", "0", "3.14", "-2.5"]
