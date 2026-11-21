"""WCAG 2.2 contrast ratios (SC 1.4.3, 1.4.6, 1.4.11). Thresholds are exact: 4.49 fails 4.5."""

from dataclasses import dataclass

from .config import Brand, Pair, PairKind, PairLevel, Theme

# (kind, level) -> minimum ratio. UI components have no AAA criterion, so both levels use 3.
THRESHOLDS: dict[tuple[PairKind, PairLevel], float] = {
    ("text", "aa"): 4.5,
    ("text", "aaa"): 7.0,
    ("large-text", "aa"): 3.0,
    ("large-text", "aaa"): 4.5,
    ("ui", "aa"): 3.0,
    ("ui", "aaa"): 3.0,
}


@dataclass(frozen=True)
class ContrastRow:
    theme: Theme
    fg: str
    bg: str
    fg_hex: str
    bg_hex: str
    kind: PairKind
    level: PairLevel
    ratio: float
    required: float
    passes_declared: bool
    passes_aa: bool
    passes_aaa: bool
    use: str


def luminance(hex_colour: str) -> float:
    digits = hex_colour.lstrip("#")
    channels = [int(digits[i : i + 2], 16) / 255 for i in (0, 2, 4)]
    linear = [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in channels]
    return 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]


def ratio(first: str, second: str) -> float:
    high, low = sorted((luminance(first), luminance(second)), reverse=True)
    return (high + 0.05) / (low + 0.05)


def _row(brand: Brand, pair: Pair, theme: Theme) -> ContrastRow:
    fg_hex = brand.roles[pair.fg].value(theme)
    bg_hex = brand.roles[pair.bg].value(theme)
    value = ratio(fg_hex, bg_hex)
    required = THRESHOLDS[pair.kind, pair.level]
    return ContrastRow(
        theme=theme,
        fg=pair.fg,
        bg=pair.bg,
        fg_hex=fg_hex.upper(),
        bg_hex=bg_hex.upper(),
        kind=pair.kind,
        level=pair.level,
        ratio=value,
        required=required,
        passes_declared=value >= required,
        passes_aa=value >= THRESHOLDS[pair.kind, "aa"],
        passes_aaa=value >= THRESHOLDS[pair.kind, "aaa"],
        use=pair.use,
    )


def contrast_rows(brand: Brand) -> list[ContrastRow]:
    """Every declared pair in every theme it names, in declaration order."""
    return [_row(brand, pair, theme) for pair in brand.pairs for theme in pair.themes]
