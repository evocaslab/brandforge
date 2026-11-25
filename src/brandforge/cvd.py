"""Colour-vision-deficiency simulation and distinguishability (CIEDE2000), in pure Python.

Simulation: Machado, Oliveira & Fernandes, "A Physiologically-based Model for Simulation of Color Vision
Deficiency", IEEE TVCG 15(6), 2009, severity 1.0 matrices, applied to linear RGB.
Distance: CIEDE2000 (Sharma, Wu & Dalal 2005 reference formulation) in CIELAB, D65 white.
"""

import math
from dataclasses import dataclass
from itertools import combinations

from .config import Brand, Theme

type Matrix = tuple[tuple[float, float, float], tuple[float, float, float], tuple[float, float, float]]

# Machado et al. 2009, severity 1.0. Rows act on linear (r, g, b).
MATRICES: dict[str, Matrix] = {
    "protanopia": (
        (0.152286, 1.052583, -0.204868),
        (0.114503, 0.786281, 0.099216),
        (-0.003882, -0.048116, 1.051998),
    ),
    "deuteranopia": (
        (0.367322, 0.860646, -0.227968),
        (0.280085, 0.672501, 0.047413),
        (-0.011820, 0.042940, 0.968881),
    ),
    "tritanopia": (
        (1.255528, -0.076749, -0.178779),
        (-0.078411, 0.930809, 0.147602),
        (0.004733, 0.691367, 0.303900),
    ),
}
SIMULATIONS: tuple[str, ...] = tuple(MATRICES)
DEFAULT_ROLES: tuple[str, ...] = ("success", "warning", "danger", "info", "primary")
DEFAULT_MIN_DELTA_E = 10.0
_WHITE = (0.95047, 1.0, 1.08883)  # D65


def _to_linear(channel: int) -> float:
    c = channel / 255
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def _from_linear(value: float) -> int:
    v = min(1.0, max(0.0, value))
    c = 12.92 * v if v <= 0.0031308 else 1.055 * v ** (1 / 2.4) - 0.055
    return round(c * 255)


def _rgb(hex_colour: str) -> tuple[int, int, int]:
    d = hex_colour.lstrip("#")
    return int(d[0:2], 16), int(d[2:4], 16), int(d[4:6], 16)


def simulate(hex_colour: str, kind: str) -> str:
    """The colour as seen with the given deficiency (protanopia, deuteranopia, tritanopia), as `#RRGGBB`."""
    matrix = MATRICES[kind]
    lin = [_to_linear(c) for c in _rgb(hex_colour)]
    r, g, b = (_from_linear(sum(m * v for m, v in zip(row, lin, strict=True))) for row in matrix)
    return f"#{r:02X}{g:02X}{b:02X}"


def lab(hex_colour: str) -> tuple[float, float, float]:
    r, g, b = (_to_linear(c) for c in _rgb(hex_colour))
    x = 0.4124564 * r + 0.3575761 * g + 0.1804375 * b
    y = 0.2126729 * r + 0.7151522 * g + 0.0721750 * b
    z = 0.0193339 * r + 0.1191920 * g + 0.9503041 * b

    def f(t: float) -> float:
        return t ** (1 / 3) if t > (6 / 29) ** 3 else t / (3 * (6 / 29) ** 2) + 4 / 29

    fx, fy, fz = f(x / _WHITE[0]), f(y / _WHITE[1]), f(z / _WHITE[2])
    return 116 * fy - 16, 500 * (fx - fy), 200 * (fy - fz)


def delta_e2000(first: tuple[float, float, float], second: tuple[float, float, float]) -> float:
    """CIEDE2000 between two CIELAB colours."""
    l1, a1, b1 = first
    l2, a2, b2 = second
    c1, c2 = math.hypot(a1, b1), math.hypot(a2, b2)
    cbar7 = ((c1 + c2) / 2) ** 7
    g = 0.5 * (1 - math.sqrt(cbar7 / (cbar7 + 25**7)))
    a1p, a2p = (1 + g) * a1, (1 + g) * a2
    c1p, c2p = math.hypot(a1p, b1), math.hypot(a2p, b2)
    h1p = math.degrees(math.atan2(b1, a1p)) % 360 if c1p else 0.0
    h2p = math.degrees(math.atan2(b2, a2p)) % 360 if c2p else 0.0
    dl, dc = l2 - l1, c2p - c1p
    if c1p * c2p == 0:
        dh = 0.0
    else:
        dh = h2p - h1p
        dh -= 360 * round(dh / 360)
    dhh = 2 * math.sqrt(c1p * c2p) * math.sin(math.radians(dh / 2))
    lbar, cbar = (l1 + l2) / 2, (c1p + c2p) / 2
    if c1p * c2p == 0:
        hbar = h1p + h2p
    elif abs(h1p - h2p) <= 180:
        hbar = (h1p + h2p) / 2
    else:
        hbar = (h1p + h2p + (360 if h1p + h2p < 360 else -360)) / 2
    t = (
        1
        - 0.17 * math.cos(math.radians(hbar - 30))
        + 0.24 * math.cos(math.radians(2 * hbar))
        + 0.32 * math.cos(math.radians(3 * hbar + 6))
        - 0.20 * math.cos(math.radians(4 * hbar - 63))
    )
    sl = 1 + 0.015 * (lbar - 50) ** 2 / math.sqrt(20 + (lbar - 50) ** 2)
    sc = 1 + 0.045 * cbar
    sh = 1 + 0.015 * cbar * t
    rt = (
        -2
        * math.sqrt(cbar**7 / (cbar**7 + 25**7))
        * math.sin(math.radians(60 * math.exp(-(((hbar - 275) / 25) ** 2))))
    )
    return math.sqrt((dl / sl) ** 2 + (dc / sc) ** 2 + (dhh / sh) ** 2 + rt * (dc / sc) * (dhh / sh))


def delta_e(first_hex: str, second_hex: str) -> float:
    return delta_e2000(lab(first_hex), lab(second_hex))


@dataclass(frozen=True)
class CvdRow:
    theme: Theme
    simulation: str  # "normal" or a key of MATRICES
    first: str
    second: str
    first_hex: str  # as seen under the simulation
    second_hex: str
    delta_e: float
    minimum: float

    @property
    def passes(self) -> bool:
        return self.delta_e >= self.minimum


def groups_of(brand: Brand) -> list[list[str]]:
    """The groups to check: the declared ones, else the default status roles that exist plus `primary`."""
    if brand.cvd is not None and brand.cvd.groups:
        return [list(group) for group in brand.cvd.groups]
    present = [role for role in DEFAULT_ROLES if role in brand.roles]
    return [present] if len(present) > 1 else []


def minimum_of(brand: Brand) -> float:
    return brand.cvd.min_delta_e if brand.cvd is not None else DEFAULT_MIN_DELTA_E


def cvd_rows(brand: Brand, *, with_normal: bool = False) -> list[CvdRow]:
    """Every role pair of every group, per theme and simulation (plus normal vision when asked)."""
    minimum = minimum_of(brand)
    rows: list[CvdRow] = []
    kinds = ("normal", *SIMULATIONS) if with_normal else SIMULATIONS
    seen: set[frozenset[str]] = set()
    for group in groups_of(brand):
        for first, second in combinations(group, 2):
            pair = frozenset((first, second))
            if first == second or pair in seen:
                continue
            seen.add(pair)
            for theme in ("light", "dark"):
                a, b = brand.roles[first].value(theme), brand.roles[second].value(theme)
                for kind in kinds:
                    sa, sb = (a, b) if kind == "normal" else (simulate(a, kind), simulate(b, kind))
                    rows.append(
                        CvdRow(
                            theme,
                            kind,
                            first,
                            second,
                            sa.upper(),
                            sb.upper(),
                            delta_e(a, b) if kind == "normal" else delta_e(sa, sb),
                            minimum,
                        )
                    )
    return rows
