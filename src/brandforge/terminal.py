"""Terminal palette: each colour role as truecolor, the nearest xterm-256 and the nearest ANSI-16 colour.

`build` writes `generated/terminal.json` for CLI tools of the brand. Per role and theme it holds the `#RRGGBB` value with
its truecolor SGR parameters (`38;2;r;g;b` foreground, `48;2;r;g;b` background), the nearest xterm-256 colour and the
nearest ANSI-16 colour. "Nearest" is the smallest CIEDE2000 distance (`cvd.delta_e`), ties to the lower index.

The xterm-256 search covers only indices 16-255 (the 6x6x6 cube and the grey ramp), whose values are fixed; 0-15 are
the ANSI-16 colours, which every terminal theme redefines. The ANSI-16 match uses xterm's default values, so it is a
fallback hint, not a promise of the shown colour.

`check` reads each text role (a role used as `fg` of a `kind: text` pair) against an assumed dark and light terminal
background (`BACKGROUNDS`): a theme value under 4.5:1 on both is unreadable in any terminal, an error.

Consumers must print no colour when the `NO_COLOR` environment variable is set and not empty (https://no-color.org);
the file says so in its `no_color` field.
"""

import json
from dataclasses import dataclass
from functools import cache

from .config import GENERATED_DIR, Brand, Theme
from .contrast import THRESHOLDS, ContrastRow, ratio
from .cvd import delta_e2000, lab
from .svgtools import normalise_hex

TERMINAL_FILE = f"{GENERATED_DIR}/terminal.json"
# Assumed terminal backgrounds: a common dark one (VS Code's terminal, many dark themes) and plain white.
DARK_BACKGROUND = "#1E1E1E"
LIGHT_BACKGROUND = "#FFFFFF"
BACKGROUNDS: dict[Theme, str] = {"dark": DARK_BACKGROUND, "light": LIGHT_BACKGROUND}
DISTANCE = "CIEDE2000"
NO_COLOR_URL = "https://no-color.org"
NO_COLOR_RULE = "When the NO_COLOR environment variable is set and not empty, print no colour (no SGR colour codes at all)."
CUBE_LEVELS = (0, 95, 135, 175, 215, 255)
# xterm's default ANSI-16 colours: (name, hex). Index = position; SGR foreground 30-37, then 90-97.
ANSI16: tuple[tuple[str, str], ...] = (
    ("black", "#000000"),
    ("red", "#CD0000"),
    ("green", "#00CD00"),
    ("yellow", "#CDCD00"),
    ("blue", "#0000EE"),
    ("magenta", "#CD00CD"),
    ("cyan", "#00CDCD"),
    ("white", "#E5E5E5"),
    ("bright-black", "#7F7F7F"),
    ("bright-red", "#FF0000"),
    ("bright-green", "#00FF00"),
    ("bright-yellow", "#FFFF00"),
    ("bright-blue", "#5C5CFF"),
    ("bright-magenta", "#FF00FF"),
    ("bright-cyan", "#00FFFF"),
    ("bright-white", "#FFFFFF"),
)
ANSI_BASE = 8  # indices 0-7 are the normal colours, 8-15 the bright ones
FIRST_FIXED = 16  # the first xterm-256 index with a fixed value


def _hex(r: int, g: int, b: int) -> str:
    return f"#{r:02X}{g:02X}{b:02X}"


def _rgb(hex_colour: str) -> tuple[int, int, int]:
    digits = normalise_hex(hex_colour).lstrip("#")
    return int(digits[0:2], 16), int(digits[2:4], 16), int(digits[4:6], 16)


def xterm256(index: int) -> str:
    """The fixed value of an xterm-256 colour, 16-255 (the cube, then the grey ramp)."""
    if index < FIRST_FIXED:
        return ANSI16[index][1]
    cube = index - FIRST_FIXED
    if cube < len(CUBE_LEVELS) ** 3:
        return _hex(CUBE_LEVELS[cube // 36], CUBE_LEVELS[cube // 6 % 6], CUBE_LEVELS[cube % 6])
    grey = 8 + 10 * (index - 232)
    return _hex(grey, grey, grey)


@cache
def _labs(palette: tuple[str, ...]) -> tuple[tuple[float, float, float], ...]:
    return tuple(lab(colour) for colour in palette)


def _nearest(hex_colour: str, palette: tuple[str, ...]) -> int:
    """The position in `palette` with the smallest CIEDE2000 distance; ties go to the lower position."""
    target = lab(hex_colour)
    distances = [delta_e2000(target, other) for other in _labs(palette)]
    return min(range(len(palette)), key=lambda i: (distances[i], i))


_XTERM_FIXED = tuple(xterm256(i) for i in range(FIRST_FIXED, 256))
_ANSI_HEX = tuple(colour for _, colour in ANSI16)


def nearest_xterm256(hex_colour: str) -> int:
    return FIRST_FIXED + _nearest(hex_colour, _XTERM_FIXED)


def nearest_ansi16(hex_colour: str) -> int:
    return _nearest(hex_colour, _ANSI_HEX)


def ansi16_sgr(index: int) -> str:
    """The foreground SGR parameter of an ANSI-16 colour: 30-37, bright 90-97."""
    return str(30 + index if index < ANSI_BASE else 90 + index - ANSI_BASE)


def entry(hex_colour: str) -> dict[str, object]:
    """One role value in every terminal colour depth."""
    value = normalise_hex(hex_colour).upper()
    r, g, b = _rgb(value)
    x256 = nearest_xterm256(value)
    a16 = nearest_ansi16(value)
    return {
        "truecolor": {"hex": value, "fg": f"38;2;{r};{g};{b}", "bg": f"48;2;{r};{g};{b}"},
        "xterm256": {"index": x256, "hex": xterm256(x256), "fg": f"38;5;{x256}", "bg": f"48;5;{x256}"},
        "ansi16": {"index": a16, "name": ANSI16[a16][0], "hex": ANSI16[a16][1], "fg": ansi16_sgr(a16)},
        "contrast": {name: round(ratio(value, bg), 2) for name, bg in BACKGROUNDS.items()},
    }


def text_roles(brand: Brand) -> list[str]:
    """Roles used as `fg` of a `kind: text` pair, in first-use order."""
    found: list[str] = []
    for pair in brand.pairs:
        if pair.kind == "text" and pair.fg not in found:
            found.append(pair.fg)
    return found


def palette_json(brand: Brand) -> str:
    """The text of `generated/terminal.json`: fixed key order, no timestamps."""
    document = {
        "generator": "brandforge",
        "no_color": {"env": "NO_COLOR", "rule": NO_COLOR_RULE, "url": NO_COLOR_URL},
        "sgr": "Wrap text as ESC[<fg>m ... ESC[0m; pick truecolor when COLORTERM is truecolor or 24bit.",
        "distance": DISTANCE,
        "backgrounds": dict(BACKGROUNDS),
        "text_roles": text_roles(brand),
        "roles": {
            name: {"light": entry(role.light), "dark": entry(role.dark)} for name, role in brand.roles.items()
        },
    }
    return json.dumps(document, indent=2, ensure_ascii=False) + "\n"


@dataclass(frozen=True)
class _Best:
    background: Theme
    value: float


def _best(hex_colour: str) -> _Best:
    ratios = [_Best(name, ratio(hex_colour, bg)) for name, bg in BACKGROUNDS.items()]
    return max(ratios, key=lambda best: best.value)


def terminal_rows(brand: Brand) -> list[ContrastRow]:
    """Each text role's theme values on the better of the two terminal backgrounds; `use` shows both ratios.

    A row fails when the value is under 4.5:1 on both backgrounds (unreadable in any terminal).
    """
    required = THRESHOLDS["text", "aa"]
    rows: list[ContrastRow] = []
    for name in text_roles(brand):
        role = brand.roles.get(name)
        if role is None:
            continue
        for theme in ("light", "dark"):
            value = normalise_hex(role.value(theme)).upper()
            best = _best(value)
            both = ", ".join(
                f"{ratio(value, bg):.2f}:1 on {bg_name} {bg}" for bg_name, bg in BACKGROUNDS.items()
            )
            rows.append(
                ContrastRow(
                    theme=theme,
                    fg=name,
                    bg=f"{best.background} terminal",
                    fg_hex=value,
                    bg_hex=BACKGROUNDS[best.background],
                    kind="text",
                    level="aa",
                    ratio=best.value,
                    required=required,
                    passes_declared=best.value >= required,
                    passes_aa=best.value >= required,
                    passes_aaa=best.value >= THRESHOLDS["text", "aaa"],
                    use=f"Terminal text ({both})",
                )
            )
    return rows
