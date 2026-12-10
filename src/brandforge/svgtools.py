"""SVG helpers: safety scans, colour remapping, one-colour and dark variants, safe-zone geometry.

Masters are plain SVG with hex colours (`#RRGGBB` in `fill`, `stroke`, `stop-color` and in CSS). Remapping works on
those hex values only, so named colours and `rgb()` stay as they are (and are reported by `check`).
"""

import itertools
import math
import re
from collections.abc import Iterator
from dataclasses import dataclass, field
from xml.etree.ElementTree import Element, ParseError

from defusedxml import ElementTree as SafeET

COLOUR_PROPS = r"(?:fill|stroke|stop-color|flood-color|color)"
_HEX_VALUE = re.compile(
    rf"(?P<pre>(?<![-\w]){COLOUR_PROPS}\s*[=:]\s*[\"']?\s*)(?P<hex>#[0-9A-Fa-f]{{3}}(?:[0-9A-Fa-f]{{3}})?)(?![0-9A-Fa-f\w])",
)
_ANY_VALUE = re.compile(
    rf"(?P<pre>(?<![-\w]){COLOUR_PROPS}\s*[=:]\s*[\"']?\s*)"
    r"(?P<val>url\([^)]*\)|rgba?\([^)]*\)|hsla?\([^)]*\)|#[0-9A-Fa-f]{3,8}|[A-Za-z]+)(?![\w(])",
)
_KEEP = frozenset({"none", "currentcolor", "transparent", "inherit", "context-fill", "context-stroke"})
_SVG_OPEN = re.compile(r"<svg\b[^>]*>")
_XMLNS = re.compile(r"""\sxmlns(?::\w+)?\s*=\s*(?:"[^"]*"|'[^']*')""")
_HREF = re.compile(r"""\b(?:xlink:)?href\s*=\s*(?:"([^"]*)"|'([^']*)')""")
_NUMBER = re.compile(r"[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?")

SAFE_TOLERANCE = 0.002  # fraction of the viewBox width


@dataclass(frozen=True)
class SvgIssue:
    code: str
    message: str


def normalise_hex(value: str) -> str:
    digits = value.lstrip("#").upper()
    if len(digits) == 3:
        digits = "".join(ch * 2 for ch in digits)
    return f"#{digits}"


def parse(text: str) -> Element:
    """Parse SVG text with a safe parser; raises ParseError on bad XML."""
    return SafeET.fromstring(text)


def local(tag: str) -> str:
    return tag.rsplit("}", 1)[-1]


def view_box(root: Element) -> tuple[float, float, float, float] | None:
    raw = root.get("viewBox")
    if raw is None:
        return None
    nums = [float(n) for n in _NUMBER.findall(raw)]
    if len(nums) != 4:
        return None
    return nums[0], nums[1], nums[2], nums[3]


# region safety scans


def scan_safety(text: str) -> list[SvgIssue]:
    """External URLs, scripts, foreign content: an SVG asset must be self-contained."""
    issues: list[SvgIssue] = []
    body = _XMLNS.sub("", text)
    for match in re.finditer(r"https?://[^\s\"'<>)]+", body):
        issues.append(SvgIssue("svg-external-url", f"external URL {match.group(0)!r}"))  # noqa: PERF401
    for match in _HREF.finditer(body):
        target = match.group(1) if match.group(1) is not None else match.group(2)
        if not target.startswith(("#", "data:")) and not target.startswith(("http://", "https://")):
            issues.append(SvgIssue("svg-external-url", f"external reference {target!r}"))
    if re.search(r"@import\b", body):
        issues.append(SvgIssue("svg-external-url", "CSS @import"))
    if re.search(r"<script\b", body, re.IGNORECASE):
        issues.append(SvgIssue("svg-script", "<script> element"))
    if re.search(r"<foreignObject\b", body, re.IGNORECASE):
        issues.append(SvgIssue("svg-foreign-object", "<foreignObject> element"))
    return issues


def is_animated(text: str) -> bool:
    return bool(
        re.search(r"<(?:animate|animateTransform|animateMotion|set)\b|@keyframes|animation\s*:", text)
    )


def has_reduced_motion_block(text: str) -> bool:
    return "prefers-reduced-motion" in text


# endregion
# region colours


def used_colours(text: str) -> set[str]:
    return {normalise_hex(match.group("hex")) for match in _HEX_VALUE.finditer(text)}


def unsupported_colours(text: str) -> set[str]:
    """Colour values that remapping cannot rewrite (named, rgb(), hsl(), url())."""
    found: set[str] = set()
    for match in _ANY_VALUE.finditer(text):
        value = match.group("val")
        if value.startswith("#") or value.lower() in _KEEP:
            continue
        found.add(value)
    return found


def recolour(text: str, mapping: dict[str, str]) -> str:
    """Rewrite hex colours through `mapping` (keys and values `#RRGGBB`); all hex values come out upper case."""

    def swap(match: re.Match[str]) -> str:
        colour = normalise_hex(match.group("hex"))
        return match.group("pre") + mapping.get(colour, colour)

    return _HEX_VALUE.sub(swap, text)


def to_mono(text: str) -> str:
    """Every painted colour becomes `currentColor`; `none` and `transparent` stay."""

    def swap(match: re.Match[str]) -> str:
        if match.group("val").lower() in _KEEP:
            return match.group(0)
        return match.group("pre") + "currentColor"

    return _ANY_VALUE.sub(swap, text)


def with_dark_style(text: str, mapping: dict[str, str]) -> str:
    """Normalise colours and add a `prefers-color-scheme: dark` block that swaps those in `mapping`."""
    normal = recolour(text, {})
    rules = [
        f'[{prop}="{light}" i]{{{prop}:{mapping[light]}}}'
        for light in sorted(used_colours(normal) & set(mapping))
        for prop in ("fill", "stroke")
        if f'{prop}="{light}"' in normal
    ]
    if not rules:
        return normal
    style = f"<style>@media (prefers-color-scheme: dark){{{''.join(rules)}}}</style>"
    opening = _SVG_OPEN.search(normal)
    if opening is None:
        return normal
    return normal[: opening.end()] + style + normal[opening.end() :]


def inner_and_box(text: str) -> tuple[str, str]:
    """The markup inside a master's root `<svg>` and its viewBox as text; ValueError without a viewBox."""
    box = view_box(parse(text))
    opening = _SVG_OPEN.search(text)
    if box is None or opening is None:
        msg = "master has no viewBox"
        raise ValueError(msg)
    return text[opening.end() : text.rindex("</svg>")], " ".join(f"{v:g}" for v in box)


def compose_on_background(text: str, background: str, scale: float, size: int = 512) -> str:
    """Wrap a master in an opaque square of `background`, the mark centred at `scale` of the canvas."""
    inner, vb = inner_and_box(text)
    side = size * scale
    offset = (size - side) / 2
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size} {size}" width="{size}" height="{size}">'
        f'<rect width="{size}" height="{size}" fill="{background}"/>'
        f'<svg x="{offset:g}" y="{offset:g}" width="{side:g}" height="{side:g}" viewBox="{vb}">{inner}</svg>'
        "</svg>"
    )


# endregion
# region geometry


@dataclass
class Extent:
    """Farthest reach of the drawn shapes from a centre, and what could not be measured."""

    centre: tuple[float, float]
    reach: float = 0.0
    unverified: list[str] = field(default_factory=list)

    def point(self, x: float, y: float, pad: float = 0.0) -> None:
        self.reach = max(self.reach, math.hypot(x - self.centre[0], y - self.centre[1]) + pad)

    def disc(self, cx: float, cy: float, radius: float, pad: float = 0.0) -> None:
        self.reach = max(self.reach, math.hypot(cx - self.centre[0], cy - self.centre[1]) + radius + pad)


_SKIP_TAGS = frozenset(
    {"defs", "style", "mask", "clipPath", "symbol", "title", "desc", "metadata", "marker", "pattern"}
)
_ARG_COUNT = {"m": 2, "l": 2, "h": 1, "v": 1, "c": 6, "s": 4, "q": 4, "t": 2, "a": 7, "z": 0}


def _num(element: Element, name: str, default: float = 0.0) -> float:
    raw = element.get(name)
    if raw is None:
        return default
    found = _NUMBER.match(raw.strip())
    return float(found.group(0)) if found else default


def _sample(points: list[tuple[float, float]], extent: Extent, pad: float) -> None:
    for x, y in points:
        extent.point(x, y, pad)


def _bezier(ctrl: list[tuple[float, float]], steps: int = 24) -> list[tuple[float, float]]:
    out: list[tuple[float, float]] = []
    for i in range(steps + 1):
        t = i / steps
        pts: list[tuple[float, float]] = list(ctrl)
        while len(pts) > 1:
            pts = [((1 - t) * a[0] + t * b[0], (1 - t) * a[1] + t * b[1]) for a, b in itertools.pairwise(pts)]
        out.append(pts[0])
    return out


def _arc(
    start: tuple[float, float],
    rx: float,
    ry: float,
    rotation: float,
    large: bool,  # noqa: FBT001
    sweep: bool,  # noqa: FBT001
    end: tuple[float, float],
    steps: int = 48,
) -> list[tuple[float, float]]:
    """Points along an SVG elliptical arc (endpoint to centre parameterisation, SVG 1.1 appendix F.6)."""
    if rx == 0 or ry == 0 or start == end:
        return [start, end]
    rx, ry = abs(rx), abs(ry)
    phi = math.radians(rotation)
    cos_p, sin_p = math.cos(phi), math.sin(phi)
    dx, dy = (start[0] - end[0]) / 2, (start[1] - end[1]) / 2
    x1 = cos_p * dx + sin_p * dy
    y1 = -sin_p * dx + cos_p * dy
    lam = x1**2 / rx**2 + y1**2 / ry**2
    if lam > 1:
        rx, ry = rx * math.sqrt(lam), ry * math.sqrt(lam)
    num = rx**2 * ry**2 - rx**2 * y1**2 - ry**2 * x1**2
    den = rx**2 * y1**2 + ry**2 * x1**2
    coef = math.sqrt(max(0.0, num / den)) * (-1 if large == sweep else 1)
    cxp, cyp = coef * rx * y1 / ry, -coef * ry * x1 / rx
    cx = cos_p * cxp - sin_p * cyp + (start[0] + end[0]) / 2
    cy = sin_p * cxp + cos_p * cyp + (start[1] + end[1]) / 2

    def angle(ux: float, uy: float, vx: float, vy: float) -> float:
        return math.atan2(ux * vy - uy * vx, ux * vx + uy * vy)

    theta = angle(1, 0, (x1 - cxp) / rx, (y1 - cyp) / ry)
    delta = angle((x1 - cxp) / rx, (y1 - cyp) / ry, (-x1 - cxp) / rx, (-y1 - cyp) / ry)
    if not sweep and delta > 0:
        delta -= 2 * math.pi
    elif sweep and delta < 0:
        delta += 2 * math.pi
    out: list[tuple[float, float]] = []
    for i in range(steps + 1):
        a = theta + delta * i / steps
        px, py = rx * math.cos(a), ry * math.sin(a)
        out.append((cos_p * px - sin_p * py + cx, sin_p * px + cos_p * py + cy))
    return out


def path_points(data: str) -> list[tuple[float, float]]:  # noqa: C901, PLR0912, PLR0915 (one small state machine)
    """Vertices and curve samples of a path `d` string; raises ValueError on malformed data."""
    tokens = re.findall(r"[MmLlHhVvCcSsQqTtAaZz]|" + _NUMBER.pattern, data)
    points: list[tuple[float, float]] = []
    cur = start = (0.0, 0.0)
    prev_ctrl: tuple[float, float] | None = None
    prev_cmd = ""
    i = 0
    cmd = ""
    while i < len(tokens):
        if tokens[i].isalpha():
            cmd = tokens[i]
            i += 1
            if cmd in "Zz":
                cur = start
                points.append(cur)
                prev_ctrl, prev_cmd = None, "z"
                continue
        if not cmd:
            msg = "path data starts with a number"
            raise ValueError(msg)
        low = cmd.lower()
        count = _ARG_COUNT[low]
        args = [float(t) for t in tokens[i : i + count]]
        if len(args) < count or any(t.isalpha() for t in tokens[i : i + count]):
            msg = f"path command {cmd!r} has too few numbers"
            raise ValueError(msg)
        i += count
        rel = cmd.islower()
        ox, oy = cur if rel else (0.0, 0.0)
        ctrl: tuple[float, float] | None = None
        if low == "m":
            cur = (args[0] + ox, args[1] + oy)
            start = cur
            points.append(cur)
            cmd = "l" if rel else "L"
        elif low == "l":
            cur = (args[0] + ox, args[1] + oy)
            points.append(cur)
        elif low == "h":
            cur = (args[0] + ox, cur[1])
            points.append(cur)
        elif low == "v":
            cur = (cur[0], args[0] + oy)
            points.append(cur)
        elif low == "c":
            p1, p2, end = (
                (args[0] + ox, args[1] + oy),
                (args[2] + ox, args[3] + oy),
                (args[4] + ox, args[5] + oy),
            )
            points.extend(_bezier([cur, p1, p2, end]))
            cur, ctrl = end, p2
        elif low == "s":
            p1 = (
                (2 * cur[0] - prev_ctrl[0], 2 * cur[1] - prev_ctrl[1])
                if prev_ctrl and prev_cmd in "cs"
                else cur
            )
            p2, end = (args[0] + ox, args[1] + oy), (args[2] + ox, args[3] + oy)
            points.extend(_bezier([cur, p1, p2, end]))
            cur, ctrl = end, p2
        elif low == "q":
            p1, end = (args[0] + ox, args[1] + oy), (args[2] + ox, args[3] + oy)
            points.extend(_bezier([cur, p1, end]))
            cur, ctrl = end, p1
        elif low == "t":
            p1 = (
                (2 * cur[0] - prev_ctrl[0], 2 * cur[1] - prev_ctrl[1])
                if prev_ctrl and prev_cmd in "qt"
                else cur
            )
            end = (args[0] + ox, args[1] + oy)
            points.extend(_bezier([cur, p1, end]))
            cur, ctrl = end, p1
        else:  # arc
            end = (args[5] + ox, args[6] + oy)
            points.extend(_arc(cur, args[0], args[1], args[2], args[3] != 0, args[4] != 0, end))
            cur = end
        prev_ctrl, prev_cmd = ctrl, low
    return points


def _stroke_pad(inherited: dict[str, str]) -> float:
    if inherited.get("stroke", "none") == "none":
        return 0.0
    found = _NUMBER.match(inherited.get("stroke-width", "1").strip())
    return float(found.group(0)) / 2 if found else 0.5


def _walk(
    element: Element,
    extent: Extent,
    box: tuple[float, float, float, float],
    inherited: dict[str, str],
) -> None:
    style = dict(inherited)
    for prop in ("stroke", "stroke-width"):
        if element.get(prop) is not None:
            style[prop] = element.get(prop, "")
    tag = local(element.tag)
    if tag in _SKIP_TAGS:
        return
    if element.get("transform"):
        extent.unverified.append(f"<{tag}> has a transform")
        return
    pad = _stroke_pad(style)
    try:
        _measure(tag, element, extent, box, pad)
    except ValueError as exc:
        extent.unverified.append(f"<{tag}> {exc}")
    for child in element:
        _walk(child, extent, box, style)


def _measure(
    tag: str, element: Element, extent: Extent, box: tuple[float, float, float, float], pad: float
) -> None:
    if tag == "rect":
        x, y, w, h = (_num(element, n) for n in ("x", "y", "width", "height"))
        if x <= box[0] and y <= box[1] and x + w >= box[0] + box[2] and y + h >= box[1] + box[3]:
            return  # a full-bleed background fills the canvas by design
        _sample([(x, y), (x + w, y), (x, y + h), (x + w, y + h)], extent, pad)
    elif tag == "circle":
        extent.disc(_num(element, "cx"), _num(element, "cy"), _num(element, "r"), pad)
    elif tag == "ellipse":
        extent.disc(
            _num(element, "cx"), _num(element, "cy"), max(_num(element, "rx"), _num(element, "ry")), pad
        )
    elif tag == "line":
        _sample(
            [(_num(element, "x1"), _num(element, "y1")), (_num(element, "x2"), _num(element, "y2"))],
            extent,
            pad,
        )
    elif tag in {"polygon", "polyline"}:
        nums = [float(n) for n in _NUMBER.findall(element.get("points", ""))]
        _sample(list(zip(nums[0::2], nums[1::2], strict=False)), extent, pad)
    elif tag == "path":
        _sample(path_points(element.get("d", "")), extent, pad)
    elif tag in {"use", "image", "text", "switch"}:
        extent.unverified.append(f"<{tag}> cannot be measured")


def measure_extent(root: Element) -> Extent | None:
    """Farthest reach from the viewBox centre of the visible shapes; None when the SVG has no viewBox."""
    box = view_box(root)
    if box is None:
        return None
    extent = Extent(centre=(box[0] + box[2] / 2, box[1] + box[3] / 2))
    inherited: dict[str, str] = {}
    for key in ("stroke", "stroke-width"):
        if root.get(key) is not None:
            inherited[key] = root.get(key, "")
    for child in root:
        _walk(child, extent, box, inherited)
    return extent


# endregion
# region background tile

TILE_COVER = 0.8  # a first shape this wide and tall (fraction of the viewBox), with more on top, is a tile
_SHAPES = frozenset({"rect", "circle", "ellipse", "polygon", "path"})
_STYLE_FILL = re.compile(r"(?<![-\w])fill\s*:\s*([^;]+)")


def _shapes(element: Element, fill: str) -> Iterator[tuple[Element, str]]:
    """The painted shapes in drawing order, each with its own or inherited `fill`."""
    styled = _STYLE_FILL.search(element.get("style", ""))
    fill = styled.group(1).strip() if styled else element.get("fill", fill)
    tag = local(element.tag)
    if tag in _SKIP_TAGS:
        return
    if tag in _SHAPES or tag in {"line", "polyline", "text", "use", "image"}:
        yield element, fill
    for child in element:
        yield from _shapes(child, fill)


def _size(element: Element) -> tuple[float, float]:
    """Width and height of a shape's bounding box (transforms ignored); (0, 0) when it cannot be measured."""
    tag = local(element.tag)
    if tag == "rect":
        return _num(element, "width"), _num(element, "height")
    if tag == "circle":
        return 2 * _num(element, "r"), 2 * _num(element, "r")
    if tag == "ellipse":
        return 2 * _num(element, "rx"), 2 * _num(element, "ry")
    if tag == "polygon":
        nums = [float(n) for n in _NUMBER.findall(element.get("points", ""))]
        points = list(zip(nums[0::2], nums[1::2], strict=False))
    else:
        try:
            points = path_points(element.get("d", ""))
        except ValueError:
            return 0.0, 0.0
    if not points:
        return 0.0, 0.0
    xs, ys = [x for x, _ in points], [y for _, y in points]
    return max(xs) - min(xs), max(ys) - min(ys)


def tile_fill(root: Element) -> str | None:
    """The hex fill of the master's background tile; None when its first shape is not one."""
    box = view_box(root)
    shapes = list(_shapes(root, "#000000"))
    if box is None or len(shapes) < 2:  # a tile has something drawn on it
        return None
    first, fill = shapes[0]
    if local(first.tag) not in _SHAPES or not re.fullmatch(r"#(?:[0-9A-Fa-f]{3}){1,2}", fill):
        return None
    width, height = _size(first)
    if width < TILE_COVER * box[2] or height < TILE_COVER * box[3]:
        return None
    return normalise_hex(fill)


# endregion

__all__ = [
    "Element",
    "Extent",
    "ParseError",
    "SvgIssue",
    "compose_on_background",
    "has_reduced_motion_block",
    "is_animated",
    "measure_extent",
    "normalise_hex",
    "parse",
    "path_points",
    "recolour",
    "scan_safety",
    "tile_fill",
    "to_mono",
    "unsupported_colours",
    "used_colours",
    "view_box",
    "with_dark_style",
]
