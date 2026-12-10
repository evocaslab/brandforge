"""One moment of an animation stylesheet, as written by `brandforge.animation.css`.

`static_rules` computes what each target looks like at a time and writes it as plain CSS, so it also holds where nothing
animates (reduced motion, a renderer without CSS animation). `freeze` keeps the animations and pauses them at a time,
which leaves the easing to the browser that shows the frame.
"""

import math
import re
from collections.abc import Sequence

from .timeline import num

_KEYFRAMES = re.compile(r"@keyframes\s+([\w-]+)\{((?:[^{}]|\{[^{}]*\})*)\}")
_FRAME = re.compile(r"([^{}]+)\{([^{}]*)\}")
_RULE = re.compile(r"([^{}]+)\{([^{}]*)\}")
# One item of an `animation:` list as `animation.css` writes it: name, duration, easing, delay, iterations.
_USE = re.compile(
    r"(?P<name>[\w-]+) (?P<length>[\d.]+)s (?P<ease>[A-Za-z-]+(?:\([^)]*\))?)(?: (?P<delay>-?[\d.]+)s)?"
    r"(?P<count> infinite| \d+)? both"
)
_VALUE = re.compile(r"#(?:[0-9A-Fa-f]{6}|[0-9A-Fa-f]{3})(?![0-9A-Fa-f])|-?(?:\d+(?:\.\d+)?|\.\d+)")
_BEZIER = {
    "linear": (0.0, 0.0, 1.0, 1.0),
    "ease": (0.25, 0.1, 0.25, 1.0),
    "ease-in": (0.42, 0.0, 1.0, 1.0),
    "ease-out": (0.0, 0.0, 0.58, 1.0),
    "ease-in-out": (0.42, 0.0, 0.58, 1.0),
}
_TIMING = "animation-timing-function"


def _bezier(points: Sequence[float], progress: float) -> float:
    x1, y1, x2, y2 = points

    def at(s: float, a: float, b: float) -> float:
        return 3 * (1 - s) ** 2 * s * a + 3 * (1 - s) * s**2 * b + s**3

    low, high = 0.0, 1.0
    for _ in range(40):  # x grows with s, so bisect for the s whose x is the progress
        middle = (low + high) / 2
        low, high = (middle, high) if at(middle, x1, x2) < progress else (low, middle)
    return round(at(low, y1, y2), 6)  # keeps 0.5 at 0.5, so halves round the same way everywhere


def _eased(ease: str, progress: float) -> float:
    if progress <= 0 or progress >= 1:
        return min(max(progress, 0.0), 1.0)
    name, _, args = ease.lower().partition("(")  # CSS keywords ignore case
    name = name.strip()
    values = [a.strip() for a in args.rstrip(")").split(",")]
    if name in {"step-start", "step-end"}:
        return 1.0 if name == "step-start" else 0.0
    if name == "steps":
        jumps = int(values[0]) if values[0].isdigit() else 0
        if jumps == 0:  # not valid CSS: show plain progress
            return progress
        first = len(values) > 1 and values[1] in {"start", "jump-start"}
        return (math.floor(progress * jumps) + first) / jumps
    points = [float(v) for v in values] if name == "cubic-bezier" else _BEZIER.get(name, _BEZIER["linear"])
    return _bezier(points, progress)


def _rgb(colour: str) -> list[int]:
    digits = colour[1:]
    if len(digits) == 3:
        digits = "".join(c * 2 for c in digits)
    return [int(digits[i : i + 2], 16) for i in (0, 2, 4)]


def _mix(first: str, last: str, share: float) -> str:
    """Two values of one property, `share` of the way: numbers and hex colours blend, anything else holds."""
    if first == last or _VALUE.sub("*", first) != _VALUE.sub("*", last):
        return last if share >= 1 else first
    ends = iter(_VALUE.findall(last))

    def blend(found: re.Match[str]) -> str:
        a, b = found.group(0), next(ends)
        if a.startswith("#"):
            channels = (round(x + (y - x) * share) for x, y in zip(_rgb(a), _rgb(b), strict=True))
            return "#" + "".join(f"{c:02X}" for c in channels)
        return num(float(a) + (float(b) - float(a)) * share)

    return _VALUE.sub(blend, first)


def _frames(body: str) -> list[tuple[float, dict[str, str]]]:
    """(offset 0..1, declarations) of one `@keyframes` body, in time order."""
    out: list[tuple[float, dict[str, str]]] = []
    for selectors, declarations in _FRAME.findall(body):
        values = dict(item.split(":", 1) for item in declarations.split(";") if item)
        for selector in selectors.split(","):
            word = selector.strip()
            offset = {"from": 0.0, "to": 1.0}.get(word)
            out.append((float(word.removesuffix("%")) / 100 if offset is None else offset, values))
    return sorted(out, key=lambda frame: frame[0])


def _progress(use: re.Match[str], time: float) -> float:
    """Where one animation is in its iteration at `time` (fill mode `both`; an iteration's end counts as 1)."""
    elapsed = (time - float(use["delay"] or 0)) / float(use["length"])
    count = (use["count"] or " 1").strip()
    elapsed = min(max(elapsed, 0.0), math.inf if count == "infinite" else float(count))
    if elapsed <= 0:
        return 0.0
    part = elapsed % 1
    return 1.0 if part < 1e-9 or part > 1 - 1e-9 else part


def _sample(frames: list[tuple[float, dict[str, str]]], ease: str, progress: float) -> dict[str, str]:
    out: dict[str, str] = {}
    for prop in dict.fromkeys(p for _, values in frames for p in values if p != _TIMING):
        stops = [(at, values) for at, values in frames if prop in values]
        index = max((i for i, (at, _) in enumerate(stops) if at <= progress + 1e-9), default=0)
        at, values = stops[index]
        if index == len(stops) - 1:
            out[prop] = values[prop]
            continue
        until, following = stops[index + 1]
        share = _eased(values.get(_TIMING, ease), (progress - at) / (until - at))
        out[prop] = _mix(values[prop], following[prop], share)
    return out


def static_rules(css: str, time: float) -> str:
    """`target{property:value}` rules that show the animated targets as they are at `time` seconds.

    `css` is the content of the `no-preference` block without replay copies. As in CSS, the last `animation:` rule of a
    selector wins, and within its list the last animation that drives a property.
    """
    keyframes = {name: _frames(body) for name, body in _KEYFRAMES.findall(css)}
    animations: dict[str, str] = {}
    origins: dict[str, str] = {}
    for selector, body in _RULE.findall(_KEYFRAMES.sub("", css)):
        if body.startswith("animation:"):
            animations[selector] = body
        else:
            origins[selector] = body
    out: list[str] = []
    for selector, body in animations.items():
        values: dict[str, str] = {}
        for use in _USE.finditer(body):
            values.update(_sample(keyframes[use["name"]], use["ease"], _progress(use, time)))
        declarations = [f"{prop}:{value}" for prop, value in values.items()]
        if "transform" in values and selector in origins:
            declarations.insert(0, origins[selector])
        out.append(f"{selector}{{{';'.join(declarations)}}}")
    return "".join(out)


def freeze(css: str, time: float) -> str:
    """The same stylesheet with every animation paused at `time` seconds."""

    def pause(use: re.Match[str]) -> str:
        delay = num(float(use["delay"] or 0) - time)
        return f"{use['name']} {use['length']}s {use['ease']} {delay}s{use['count'] or ''} both paused"

    return _USE.sub(pause, css)
