"""README banner (light and dark SVG), the `readme-header.md` snippet, and the social preview cards.

The text is drawn as SVG paths from the kit's own font file (no `<text>`), so GitHub and every viewer render the same
shapes without the font installed. The font is the first `fonts` family (`sans` first, then declaration order) with a
`files` entry that exists in the kit; of its files, the one whose weight is closest to 600. Advances come from `hmtx`,
pair kerning from the font's GPOS `kern` feature; there is no other shaping (no ligatures, left-to-right only).
Without a usable font file the banner and cards show the mark only, and `check` warns (`banner-no-font`).

Output, under `generated/`:

- `banner.svg` (GitHub light) and `banner-dark.svg` (GitHub dark): transparent, the mark at left, the name in the
  default language and a smaller tagline; the dark one has the mark in its dark colours;
- `readme-header.md`: a `<picture>` that switches between the two with `prefers-color-scheme`;
- `png/social-1200x630.png` and `png/social-1280x640.png`: opaque cards on the `icons.background_role` colour.

The text colour is the role `ink` when the kit has it, else the `fg` of the first `text` pair (else the first role):
its light value on the light banner and the cards, its dark value on the dark banner.
"""

import html
from collections.abc import Mapping
from dataclasses import dataclass
from pathlib import Path
from typing import Protocol, cast

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

from .config import GENERATED_DIR, KIT_DIR, Brand, Font, FontFile, Theme
from .contrast import THRESHOLDS, ContrastRow, ratio
from .fonts import locate
from .svgtools import inner_and_box, normalise_hex

BANNER_FILE = f"{GENERATED_DIR}/banner.svg"
BANNER_DARK_FILE = f"{GENERATED_DIR}/banner-dark.svg"
HEADER_FILE = f"{GENERATED_DIR}/readme-header.md"
SOCIAL_SIZES = ((1200, 630), (1280, 640))  # Open Graph's 1.91:1 card and GitHub's social preview
TEXT_ROLE = "ink"
TARGET_WEIGHT = 600
# GitHub's page backgrounds behind a README: light, and the default dark theme.
GITHUB: dict[Theme, str] = {"light": "#FFFFFF", "dark": "#0D1117"}

# Banner geometry in px (the SVG's own size): the mark is a square at left, the text block to its right.
HEIGHT = 120
MARK = 96
MARK_Y = 12
GAP = 24
NAME_SIZE = 48
NAME_BASELINE = 58
TAG_SIZE = 22
TAG_BASELINE = 93
PAD_RIGHT = 4  # room for a last glyph that overhangs its advance

# Social card geometry, as fractions of the card height; text never comes closer to the sides than SIDE.
CARD_MARK = 0.34
CARD_NAME = 0.12
CARD_TAG = 0.055
CARD_SIDE = 80
NO_FONT_MARK = 0.5


def num(value: float) -> str:
    """A coordinate with at most two decimals and no trailing zeros (`-0` is `0`), so output is stable."""
    text = f"{value:.2f}".rstrip("0").rstrip(".")
    return "0" if text in {"-0", ""} else text


# region font


def weight_distance(file: FontFile, target: int = TARGET_WEIGHT) -> int:
    """How far the file's weight (or weight range of a variable font) is from `target`."""
    if isinstance(file.weight, int):
        return abs(file.weight - target)
    low, _, high = file.weight.partition(" ")
    lo, hi = int(low), int(high or low)
    return 0 if lo <= target <= hi else min(abs(lo - target), abs(hi - target))


def _families(brand: Brand) -> list[Font]:
    names = sorted(
        brand.fonts, key=lambda name: name != "sans"
    )  # stable: `sans` first, then declaration order
    return [brand.fonts[name] for name in names]


def font_files(kit: Path, brand: Brand, weight: int = TARGET_WEIGHT) -> list[Path]:
    """The existing files of the first family that has one, nearest to `weight` first."""
    for font in _families(brand):
        found = [
            (path, file)
            for file in font.files
            if (path := locate(kit, file.path, brand.family_dirs)) is not None and path.is_file()
        ]
        if found:
            return [path for path, _ in sorted(found, key=lambda item: weight_distance(item[1], weight))]
    return []


def font_file(kit: Path, brand: Brand) -> Path | None:
    """The banner's font file (see the module docstring); None when no declared file exists in the kit."""
    return next(iter(font_files(kit, brand)), None)


class _Glyph(Protocol):
    def draw(self, pen: object) -> None: ...


class _Metrics(Protocol):
    def __getitem__(self, name: str) -> tuple[int, int]: ...


class _Head(Protocol):
    unitsPerEm: int  # noqa: N815  # the OpenType field name


class Face:
    """One font file, ready to turn a string into an SVG path."""

    def __init__(self, path: Path) -> None:
        self._font: TTFont = TTFont(path)
        self._glyphs = cast("Mapping[str, _Glyph]", self._font.getGlyphSet())
        self._cmap: dict[int, str] = self._font.getBestCmap() or {}
        # fontTools has no stubs: the tables are typed here by the members this module reads.
        self._hmtx = cast("_Metrics", cast("object", self._font["hmtx"]))
        self.upm = int(cast("_Head", cast("object", self._font["head"])).unitsPerEm)
        self.cap_height = int(getattr(self._font["OS/2"], "sCapHeight", 0) or self.upm * 0.7)
        self._kern = _kern_subtables(self._font)

    def has(self, char: str) -> bool:
        return ord(char) in self._cmap

    def missing(self, text: str) -> str:
        """The characters of `text` the font has no glyph for, each once, in order (spaces are never missing)."""
        return "".join(dict.fromkeys(c for c in text if not c.isspace() and ord(c) not in self._cmap))

    def _names(self, text: str) -> list[str]:
        return [self._cmap.get(ord(char), ".notdef") for char in text]

    def _advances(self, names: list[str]) -> list[int]:
        """Font units per glyph: its advance plus the kerning with the next glyph."""
        out: list[int] = []
        for index, name in enumerate(names):
            advance = int(self._hmtx[name][0])
            if index + 1 < len(names):
                advance += _kern_value(self._kern, name, names[index + 1])
            out.append(advance)
        return out

    def width(self, text: str, size: float) -> float:
        return sum(self._advances(self._names(text))) * size / self.upm

    def path(self, text: str, size: float, x: float, baseline: float) -> str:
        """The outline of `text` at `size` px, its origin at (`x`, `baseline`), as path data."""
        scale = size / self.upm
        pen = SVGPathPen(self._glyphs, ntos=num)
        cursor = 0
        names = self._names(text)
        for name, advance in zip(names, self._advances(names), strict=True):
            moved = TransformPen(pen, (scale, 0, 0, -scale, x + cursor * scale, baseline))
            self._glyphs[name].draw(moved)
            cursor += advance
        return str(pen.getCommands())


def _kern_subtables(font: TTFont) -> list[list[object]]:
    """The pair-adjustment subtables of the GPOS `kern` feature, grouped by lookup, in lookup order."""
    if "GPOS" not in font:
        return []
    table = font["GPOS"].table
    if table.FeatureList is None or table.LookupList is None:
        return []
    indices = sorted(
        {
            index
            for record in table.FeatureList.FeatureRecord
            if record.FeatureTag == "kern"
            for index in record.Feature.LookupListIndex
        }
    )
    lookups: list[list[object]] = []
    for index in indices:
        lookup = table.LookupList.Lookup[index]
        subtables = [
            sub.ExtSubTable if lookup.LookupType == 9 else sub
            for sub in lookup.SubTable
            if lookup.LookupType == 2 or (lookup.LookupType == 9 and sub.ExtensionLookupType == 2)
        ]
        lookups.append(subtables)
    return lookups


def _kern_value(lookups: list[list[object]], left: str, right: str) -> int:
    """The x-advance adjustment of the pair (font units): in each lookup the first subtable that applies."""
    total = 0
    for subtables in lookups:
        for sub in subtables:
            found = _pair_adjustment(sub, left, right)
            if found is not None:
                total += found
                break
    return total


def _pair_adjustment(sub: object, left: str, right: str) -> int | None:
    coverage: list[str] = getattr(getattr(sub, "Coverage", None), "glyphs", [])
    if left not in coverage:
        return None
    if getattr(sub, "Format", 0) == 1:
        pair_set = getattr(sub, "PairSet", [])[coverage.index(left)]
        for record in getattr(pair_set, "PairValueRecord", []):
            if getattr(record, "SecondGlyph", None) == right:
                return int(getattr(getattr(record, "Value1", None), "XAdvance", 0) or 0)
        return None
    first: dict[str, int] = getattr(getattr(sub, "ClassDef1", None), "classDefs", {})
    second: dict[str, int] = getattr(getattr(sub, "ClassDef2", None), "classDefs", {})
    class1 = getattr(sub, "Class1Record", [])[first.get(left, 0)]
    value = getattr(getattr(class1, "Class2Record", [])[second.get(right, 0)], "Value1", None)
    return int(getattr(value, "XAdvance", 0) or 0)


def _face(path: Path) -> Face | None:
    try:
        return Face(path)
    except Exception:  # noqa: BLE001  # font parsers raise many types on a corrupt file; `check` reports it
        return None


def load_face(kit: Path, brand: Brand) -> Face | None:
    """The banner's font, or None when there is no usable file (missing or unreadable)."""
    path = font_file(kit, brand)
    return None if path is None else _face(path)


def load_faces(kit: Path, brand: Brand, weight: int) -> list[Face]:
    """Every readable file of `font_files`: split subsets (Latin, Cyrillic) complete each other."""
    return [face for path in font_files(kit, brand, weight) if (face := _face(path)) is not None]


# endregion
# region colours


def text_role(brand: Brand) -> str:
    """The role the banner text is painted in: `ink`, else the first `text` pair's fg, else the first role."""
    if TEXT_ROLE in brand.roles:
        return TEXT_ROLE
    for pair in brand.pairs:
        if pair.kind == "text" and pair.fg in brand.roles:
            return pair.fg
    return next(iter(brand.roles))


def text_colour(brand: Brand, theme: Theme) -> str:
    return normalise_hex(brand.roles[text_role(brand)].value(theme)).upper()


# endregion
# region output


@dataclass(frozen=True)
class Card:
    path: str  # relative to the kit
    svg: str
    width: int
    height: int


@dataclass(frozen=True)
class Banners:
    texts: dict[str, str]  # relative path -> content
    cards: tuple[Card, ...]


def _nested(mark: str, x: float, y: float, side: float) -> str:
    inner, box = inner_and_box(mark)
    return f'<svg x="{num(x)}" y="{num(y)}" width="{num(side)}" height="{num(side)}" viewBox="{box}">{inner}</svg>'


def _open(width: float, height: float, name: str) -> str:
    label = html.escape(name)
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {num(width)} {num(height)}" '
        f'width="{num(width)}" height="{num(height)}" role="img" aria-label="{label}"><title>{label}</title>'
    )


def _text(face: Face, text: str, size: float, x: float, baseline: float, colour: str) -> str:
    if not text:
        return ""
    return f'<path fill="{colour}" d="{face.path(text, size, x, baseline)}"/>'


def banner_svg(mark: str | None, face: Face | None, name: str, tagline: str, colour: str) -> tuple[str, int]:
    """One banner and its width in px."""
    parts: list[str] = []
    x = 0.0
    if mark is not None:
        parts.append(_nested(mark, 0, MARK_Y, MARK))
        x = MARK + GAP
    width = float(MARK if mark is not None else 0)
    if face is not None:
        parts.append(_text(face, name, NAME_SIZE, x, NAME_BASELINE, colour))
        parts.append(_text(face, tagline, TAG_SIZE, x, TAG_BASELINE, colour))
        width = x + max(face.width(name, NAME_SIZE), face.width(tagline, TAG_SIZE)) + PAD_RIGHT
    pixels = max(1, round(width))
    return _open(pixels, HEIGHT, name) + "".join(parts) + "</svg>\n", pixels


def card_svg(
    mark: str | None,
    face: Face | None,
    name: str,
    tagline: str,
    *,
    size: tuple[int, int],
    background: str,
    colour: str,
) -> str:
    """An opaque social card: the mark centred above the name and the tagline."""
    width, height = size
    parts = [f'<rect width="{width}" height="{height}" fill="{background}"/>']
    if face is None:
        side = height * NO_FONT_MARK
        if mark is not None:
            parts.append(_nested(mark, (width - side) / 2, (height - side) / 2, side))
        return _open(width, height, name) + "".join(parts) + "</svg>\n"
    room = width - 2 * CARD_SIDE
    name_size = height * CARD_NAME
    tag_size = height * CARD_TAG
    name_size *= min(1.0, room / max(face.width(name, name_size), 1))
    tag_size *= min(1.0, room / max(face.width(tagline, tag_size), 1))
    cap = face.cap_height / face.upm
    side = height * CARD_MARK if mark is not None else 0
    gap_mark = name_size * 0.6 if mark is not None else 0
    gap_tag = tag_size * 1.2 if tagline else 0
    block = side + gap_mark + name_size * cap + gap_tag + (tag_size * cap if tagline else 0)
    top = (height - block) / 2
    if mark is not None:
        parts.append(_nested(mark, (width - side) / 2, top, side))
    name_base = top + side + gap_mark + name_size * cap
    name_x = (width - face.width(name, name_size)) / 2
    parts.append(_text(face, name, name_size, name_x, name_base, colour))
    tag_x = (width - face.width(tagline, tag_size)) / 2
    parts.append(_text(face, tagline, tag_size, tag_x, name_base + gap_tag + tag_size * cap, colour))
    return _open(width, height, name) + "".join(parts) + "</svg>\n"


def readme_header(name: str, width: int) -> str:
    """The `<picture>` for the top of a README, with paths from the repository root."""
    light, dark = f"{KIT_DIR}/{BANNER_FILE}", f"{KIT_DIR}/{BANNER_DARK_FILE}"
    return (
        "<picture>\n"
        f'  <source media="(prefers-color-scheme: dark)" srcset="{dark}">\n'
        f'  <img alt="{html.escape(name)}" src="{light}" width="{width}">\n'
        "</picture>\n"
    )


def render(kit: Path, brand: Brand, light_mark: str | None, dark_mark: str | None) -> Banners | None:
    """Every banner output; None when the kit has neither a mark nor a usable font file."""
    face = load_face(kit, brand)
    if light_mark is None and face is None:
        return None
    name = brand.name[brand.default_language]
    tagline = brand.tagline[brand.default_language]
    light, width = banner_svg(light_mark, face, name, tagline, text_colour(brand, "light"))
    dark, _ = banner_svg(dark_mark, face, name, tagline, text_colour(brand, "dark"))
    background = normalise_hex(brand.roles[brand.icons.background_role].light).upper()
    cards = tuple(
        Card(
            f"{GENERATED_DIR}/png/social-{w}x{h}.png",
            card_svg(
                light_mark,
                face,
                name,
                tagline,
                size=(w, h),
                background=background,
                colour=text_colour(brand, "light"),
            ),
            w,
            h,
        )
        for w, h in SOCIAL_SIZES
    )
    texts = {BANNER_FILE: light, BANNER_DARK_FILE: dark, HEADER_FILE: readme_header(name, width)}
    return Banners(texts, cards)


def contrast_rows(kit: Path, brand: Brand) -> list[ContrastRow]:
    """The banner text on GitHub's light and dark page (normal text, 4.5:1); empty when no text is drawn."""
    if load_face(kit, brand) is None:
        return []
    role = text_role(brand)
    required = THRESHOLDS["text", "aa"]
    rows: list[ContrastRow] = []
    for theme, page in GITHUB.items():
        colour = text_colour(brand, theme)
        value = ratio(colour, page)
        rows.append(
            ContrastRow(
                theme=theme,
                fg=f"banner {role}",
                bg=f"GitHub {theme}",
                fg_hex=colour,
                bg_hex=page,
                kind="text",
                level="aa",
                ratio=value,
                required=required,
                passes_declared=value >= required,
                passes_aa=value >= required,
                passes_aaa=value >= THRESHOLDS["text", "aaa"],
                use=f"README banner text on GitHub's {theme} page",
            )
        )
    return rows


# endregion
