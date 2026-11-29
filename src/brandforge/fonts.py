"""Self-hosted brand fonts: `@font-face` rules, file lookup, `unicode-range` parsing and glyph coverage.

Font paths in brand.yaml are relative to the kit. `tokens.css` lives in `<kit>/generated/`, so its urls are the kit path
behind `../`; the preview embeds the same files as base64 `data:` URIs instead.
"""

import base64
import re
from collections.abc import Callable, Iterator
from pathlib import Path

from fontTools.ttLib import TTFont

from .config import Brand, Font, FontFile

WOFF2_MAGIC = b"wOF2"
# Latin basic letters, the full Ukrainian alphabet (ґ є і ї included) and the typographic apostrophe.
UKRAINIAN_UPPER = "АБВГҐДЕЄЖЗИІЇЙКЛМНОПРСТУФХЦЧШЩЬЮЯ"
DEFAULT_REQUIRED_CHARS = (
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz" + UKRAINIAN_UPPER + UKRAINIAN_UPPER.lower() + "’"
)
_MAX_CODEPOINT = 0x10FFFF


def font_files(brand: Brand) -> Iterator[tuple[str, Font, FontFile]]:
    for name, font in brand.fonts.items():
        for file in font.files:
            yield name, font, file


def locate(kit: Path, rel: str, family_dirs: tuple[str, ...] = ()) -> Path | None:
    """The file inside the kit or one of its family directories (`extends:`), or None when the path leaves them."""
    target = (kit / rel).resolve()
    bases = (kit, *(kit / d for d in family_dirs))
    return target if any(target.is_relative_to(base.resolve()) for base in bases) else None


def _css_string(value: str) -> str:
    return '"' + value.replace("\\", "\\\\").replace('"', '\\"') + '"'


def face_url(file: FontFile) -> str:
    """Url of the file seen from `<kit>/generated/`."""
    return "../" + file.path.replace("\\", "/")


def font_face(font: Font, file: FontFile, src: str) -> str:
    lines = [
        "@font-face {",
        f"  font-family: {_css_string(font.family)};",
        f"  font-style: {file.style};",
        f"  font-weight: {file.weight};",
        "  font-display: swap;",
        f'  src: url({_css_string(src)}) format("woff2");',
    ]
    if file.unicode_range is not None:
        lines.append(f"  unicode-range: {file.unicode_range};")
    lines.append("}")
    return "\n".join(lines)


def font_faces(brand: Brand, src_of: Callable[[FontFile], str | None]) -> list[str]:
    """One `@font-face` rule per declared file; `src_of` returns its url, or None to skip the file."""
    rules: list[str] = []
    for _name, font, file in font_files(brand):
        src = src_of(file)
        if src is not None:
            rules.append(font_face(font, file, src))
    return rules


def data_uri(path: Path) -> str:
    return "data:font/woff2;base64," + base64.b64encode(path.read_bytes()).decode("ascii")


def embedded_size(kit: Path, brand: Brand) -> tuple[int, int]:
    """(number of declared files that exist, their total size in bytes)."""
    sizes = [
        p.stat().st_size
        for _n, _f, file in font_files(brand)
        if (p := locate(kit, file.path, brand.family_dirs)) and p.is_file()
    ]
    return len(sizes), sum(sizes)


def size_text(count: int, size: int) -> str:
    return f"{count} file{'s' if count != 1 else ''}, {size / 1024:.1f} KB"


def parse_ranges(spec: str) -> list[tuple[int, int]]:
    """CSS `unicode-range` value to inclusive code point ranges (`U+4??` wildcards included)."""
    ranges: list[tuple[int, int]] = []
    for item in spec.split(","):
        body = item.strip()[2:]
        if "?" in body:
            ranges.append((int(body.replace("?", "0"), 16), int(body.replace("?", "F"), 16)))
        elif "-" in body:
            low, high = body.split("-", 1)
            ranges.append((int(low, 16), int(high, 16)))
        else:
            ranges.append((int(body, 16), int(body, 16)))
    return ranges


def required_for(brand: Brand, font: Font) -> str:
    return font.required_chars or brand.required_chars or DEFAULT_REQUIRED_CHARS


def missing_chars(path: Path, chars: str, unicode_range: str | None) -> str:
    """Characters of `chars` (limited to the file's `unicode-range` when it has one) that its cmap lacks."""
    ranges = parse_ranges(unicode_range) if unicode_range else [(0, _MAX_CODEPOINT)]
    wanted = [c for c in dict.fromkeys(chars) if any(low <= ord(c) <= high for low, high in ranges)]
    with TTFont(path) as font:
        cmap = font.getBestCmap() or {}
    return "".join(c for c in wanted if ord(c) not in cmap)


def is_ofl(font: Font) -> bool:
    return bool(font.license and re.match(r"(?i)^\s*(sil[ -]+)?ofl", font.license))
