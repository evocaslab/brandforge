"""One timeline per target and property: `fade`, `fade-out`, `slide` and `colour` parts as CSS keyframes.

Every part is a segment of the animation's whole duration, so the parts of one target can follow each other (light,
hold, leave) and the sequence can loop. Between two segments the value holds; where the next one starts elsewhere, it
jumps there.
"""

from collections.abc import Mapping, Sequence
from typing import NamedTuple

from .config import TIMELINE_CHANNELS, AnimPart

EASE_TIMELINE = {"fade": "ease-out", "fade-out": "ease-in", "slide": "ease-out", "colour": "linear"}
_JUMP = 0.01  # percent of the duration between the two keyframes of an instant change


class _Segment(NamedTuple):
    start: float
    end: float
    first: str  # CSS declarations at `start`
    last: str  # CSS declarations at `end`
    ease: str


def num(value: float) -> str:
    text = f"{value:.4f}".rstrip("0").rstrip(".")
    return "0" if text in {"", "-0"} else text


def _offset(value: Sequence[float] | None) -> str:
    x, y = value if value is not None else (0.0, 0.0)
    return f"translate:{num(x)}px {num(y)}px"


def _paint(colour: str | None, own: Mapping[str, str]) -> str:
    return ";".join(f"{prop}:{colour.upper() if colour else value}" for prop, value in own.items())


def _ends(part: AnimPart, own: Mapping[str, str]) -> tuple[str, str]:
    """The declarations at the start and at the end of one part."""
    low = f"opacity:{num(part.opacity or 0)}"
    match part.preset:
        case "fade":
            return low, "opacity:1"
        case "fade-out":
            return "opacity:1", low
        case "slide":
            return _offset(part.from_offset), _offset(part.to_offset)
        case _:
            return _paint(part.from_colour, own), _paint(part.to_colour, own)


def _segments(part: AnimPart, total: float, own: Mapping[str, str]) -> list[_Segment]:
    end = total if part.duration is None else part.start + part.duration
    first, last = _ends(part, own)
    ease = part.ease or EASE_TIMELINE[part.preset]
    if not part.back:
        return [_Segment(part.start, end, first, last, ease)]
    middle = (part.start + end) / 2
    return [_Segment(part.start, middle, first, last, ease), _Segment(middle, end, last, first, ease)]


def _keyframes(segments: Sequence[_Segment], total: float) -> str:
    """Keyframe body for segments in time order that do not overlap."""
    points: list[tuple[float, str, str]] = []  # percent, declarations, timing function of what follows
    if segments[0].start > 0:
        points.append((0.0, segments[0].first, ""))
    for segment in segments:
        at, until = segment.start / total * 100, segment.end / total * 100
        if points and points[-1][0] >= at - 1e-9:  # the previous segment ends where this one starts
            previous, value, _ = points.pop()
            if value != segment.first:
                points.append((previous - _JUMP, value, "step-end"))
        elif points and points[-1][1] != segment.first:
            previous, value, _ = points.pop()
            points.append((previous, value, "step-end"))
        points.append((at, segment.first, segment.ease))
        points.append((until, segment.last, ""))
    if points[-1][0] < 100 - 1e-9:
        points.append((100.0, points[-1][1], ""))
    return "".join(
        f"{num(percent)}%{{{value}{';animation-timing-function:' + timing if timing else ''}}}"
        for percent, value, timing in points
    )


def compile_target(
    parts: Sequence[AnimPart],
    total: float,
    own: Mapping[str, str],
    *,
    name: str,
    loop: bool,
) -> tuple[str, list[str]]:
    """(keyframes, animation shorthands) for one target's timeline parts, one animation per property.

    `own` is the target's hex `fill` / `stroke` in the master; `name` prefixes the keyframe names.
    """
    keyframes: list[str] = []
    uses: list[str] = []
    for channel in dict.fromkeys(TIMELINE_CHANNELS.values()):
        chosen = sorted(
            (p for p in parts if TIMELINE_CHANNELS.get(p.preset) == channel), key=lambda p: p.start
        )
        if not chosen:
            continue
        segments = [segment for part in chosen for segment in _segments(part, total, own)]
        full = f"{name}{channel[0]}"
        keyframes.append(f"@keyframes {full}{{{_keyframes(segments, total)}}}")
        uses.append(f"{full} {num(total)}s linear{' infinite' if loop else ''} both")
    return "".join(keyframes), uses
