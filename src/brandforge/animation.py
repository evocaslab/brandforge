"""Animation presets: turn the `animation:` block of an asset into CSS inside a copy of the master SVG.

The master stays the still frame unless the animation picks one with `still`. `render` returns the animated SVG: one `<style>` whose every animation lives in
`@media (prefers-reduced-motion: no-preference)`, so the default (and the reduced-motion) look is the master itself. The
older presets end on the master's own pose; with `fade-out`, `slide` or `colour` the declaration says where it ends.
"""

import json
import re
from collections.abc import Iterable, Mapping, Sequence

from . import still, timeline
from .config import TIMELINE_CHANNELS, Animation, AnimPart

_HEX = re.compile(r"#(?:[0-9A-Fa-f]{3}){1,2}\Z")
DRAWABLE = frozenset({"path", "circle", "ellipse", "line", "polyline", "polygon", "rect"})
DEFAULT_PULSE_SCALE = 1.08
DEFAULT_SETTLE_ANGLE = -30.0
EASE_DEFAULT = {
    "draw-in": "ease-out",
    "fade": "ease-out",
    "settle-rotate": "cubic-bezier(.2,.8,.2,1)",
    "pulse": "ease-in-out",
}
EASE_IN_QUAD = "cubic-bezier(.11,0,.5,0)"
EASE_OUT_QUAD = "cubic-bezier(.5,1,.89,1)"
LOADER_FILE = "brandforge-animate.js"
DRAW_PRESETS = frozenset({"draw-in", "draw-fill"})
# `draw-fill`: the outline draws (first 64 % of the part), the fill comes in (from 52 %, 28 % long), the outline leaves.
DRAW_FILL_STEPS = ((0.0, 0.64), (0.52, 0.28), (0.76, 0.24))

_TAG = re.compile(r"<(?P<name>[A-Za-z][\w:-]*)(?P<attrs>(?:\s[^<>]*?)?)(?P<close>/?)>")
_SVG_OPEN = re.compile(r"<svg\b[^>]*>")
_REDUCED_BLOCK = re.compile(
    r"@media\s*\(\s*prefers-reduced-motion\s*:\s*(?P<mode>no-preference|reduce)\s*\)\s*\{"
)


def _attr(attrs: str, name: str) -> str | None:
    found = re.search(rf"""(?<![\w:-]){name}\s*=\s*(?:"([^"]*)"|'([^']*)')""", attrs)
    if found is None:
        return None
    return found.group(1) if found.group(1) is not None else found.group(2)


def _matches(attrs: str, selector: str) -> bool:
    wanted = selector[1:]
    if selector.startswith("#"):
        return _attr(attrs, "id") == wanted
    return wanted in (_attr(attrs, "class") or "").split()


def _all_stroked(text: str, selector: str) -> bool:
    """True when every element the selector matches carries the stroke attributes `draw-fill` animates."""
    found = [m.group("attrs") for m in _TAG.finditer(text) if _matches(m.group("attrs"), selector)]
    return all(
        _attr(attrs, "stroke") and _attr(attrs, "stroke-width") and _attr(attrs, "stroke-opacity") == "0"
        for attrs in found
    )


def target_tags(text: str, selector: str) -> list[str]:
    """Element names (`circle`, `g`, ...) of every element the selector (`#id` or `.class`) matches."""
    return [m.group("name") for m in _TAG.finditer(text) if _matches(m.group("attrs"), selector)]


def _paints(text: str, selector: str) -> list[dict[str, str]]:
    """Per element the selector matches: its own hex `fill` and `stroke` attributes, upper case."""
    out: list[dict[str, str]] = []
    for found in _TAG.finditer(text):
        attrs = found.group("attrs")
        if not _matches(attrs, selector):
            continue
        values = {prop: _attr(attrs, prop) for prop in ("fill", "stroke")}
        out.append({prop: value.upper() for prop, value in values.items() if value and _HEX.match(value)})
    return out


def _timeline_problems(master: str, animation: Animation) -> list[str]:
    out: list[str] = []
    for target in dict.fromkeys(p.target for p in animation.parts if p.preset == "colour"):
        paints = _paints(master, target)
        if paints and (not paints[0] or any(paint != paints[0] for paint in paints)):
            out.append(
                f"animation target {target!r}: colour needs a hex `fill` or `stroke` attribute on the element "
                "itself, the same on every element it matches"
            )
    claimed: dict[int, str] = {}
    for target in dict.fromkeys(p.target for p in animation.parts):
        for found in _TAG.finditer(master):
            if _matches(found.group("attrs"), target):
                other = claimed.setdefault(found.start(), target)
                if other != target:
                    out.append(
                        f"animation targets {other!r} and {target!r} match the same element; use one selector"
                    )
                    break
    return out


def _durations(part: AnimPart, total: float) -> float:
    return part.duration if part.duration is not None else max(total - part.start, 0.001)


def problems(master: str, animation: Animation) -> list[str]:
    """What is wrong with the declaration against this master: missing targets, impossible timing, bad kinds."""
    out: list[str] = []
    for part in animation.parts:
        kinds = target_tags(master, part.target)
        if not kinds:
            out.append(f"animation target {part.target!r} matches no element in the master")
        elif part.preset in DRAW_PRESETS and any(kind not in DRAWABLE for kind in kinds):
            out.append(
                f"animation target {part.target!r}: {part.preset} needs shapes (path, circle, ...), not groups"
            )
        elif part.preset == "draw-fill" and not _all_stroked(master, part.target):
            out.append(
                f"animation target {part.target!r}: draw-fill needs `stroke`, `stroke-width` and "
                '`stroke-opacity="0"` on every shape (the stroke is the outline that draws, in the fill colour)'
            )
        if part.preset == "spin" and part.end != "idle":
            length = _durations(part, animation.duration)
            if (part.spin_up or 0) + (part.settle or 0) > length + 1e-9:
                out.append(f"animation target {part.target!r}: spin_up + settle is longer than the part")
    if animation.uses_timeline:
        out.extend(_timeline_problems(master, animation))
    return out


_n = timeline.num


def _origin(part: AnimPart) -> str:
    if part.origin is None:
        return "transform-box:fill-box;transform-origin:center"
    return f"transform-box:view-box;transform-origin:{_n(part.origin[0])}px {_n(part.origin[1])}px"


def _spin_frames(part: AnimPart, length: float) -> tuple[str, float]:
    """Keyframe body and the total angle of a spin that ends at rest on a whole number of turns."""
    sign = -1 if part.direction == "ccw" else 1
    speed = part.speed or 1.0
    up = part.spin_up or 0.0
    down = 0.0 if part.end == "idle" else (part.settle or 0.0)
    cruise = max(length - up - down, 0.0)
    turns = speed * (up / 2 + cruise + down / 2)
    whole = max(1, round(turns))
    scale = whole / turns if turns else 1.0
    a1 = sign * speed * up / 2 * scale * 360
    a2 = a1 + sign * speed * cruise * scale * 360
    a3 = sign * whole * 360
    t1, t2 = up / length * 100, (up + cruise) / length * 100
    frames = [f"0%{{transform:rotate(0deg){';animation-timing-function:' + EASE_IN_QUAD if up else ''}}}"]
    if up:
        frames.append(f"{_n(t1)}%{{transform:rotate({_n(a1)}deg);animation-timing-function:linear}}")
    if down:
        frames.append(f"{_n(t2)}%{{transform:rotate({_n(a2)}deg);animation-timing-function:{EASE_OUT_QUAD}}}")
    frames.append(f"100%{{transform:rotate({_n(a3)}deg)}}")
    return "".join(frames), a3


def _part_css(index: int, part: AnimPart, total: float, suffix: str) -> tuple[str, str]:
    """(keyframes, animation shorthand) of one part. `suffix` renames the keyframes for the replay copy."""
    name = f"bk{index}{suffix}"
    length = _durations(part, total)
    ease = part.ease or EASE_DEFAULT.get(part.preset, "linear")
    delay = f"{_n(part.start)}s"
    match part.preset:
        case "draw-in":
            frames = "from{stroke-dasharray:1;stroke-dashoffset:1}to{stroke-dasharray:1;stroke-dashoffset:0}"
            use = f"{name} {_n(length)}s {ease} {delay} both"
        case "draw-fill":
            return _draw_fill(name, part, length)
        case "fade":
            frames = "from{opacity:0}to{opacity:1}"
            use = f"{name} {_n(length)}s {ease} {delay} both"
        case "settle-rotate":
            angle = part.from_angle if part.from_angle is not None else DEFAULT_SETTLE_ANGLE
            frames = f"from{{transform:rotate({_n(angle)}deg)}}to{{transform:rotate(0deg)}}"
            use = f"{name} {_n(length)}s {ease} {delay} both"
        case "pulse":
            count = part.count or 1
            peak = part.scale or DEFAULT_PULSE_SCALE
            frames = f"0%,100%{{transform:scale(1)}}50%{{transform:scale({_n(peak)})}}"
            use = f"{name} {_n(length / count)}s {ease} {delay} {count} both"
        case "spin":
            if part.end == "idle":
                return _idle_spin(name, part, length)
            frames, _ = _spin_frames(part, length)
            use = f"{name} {_n(length)}s linear {delay} both"
        case "fade-out" | "slide" | "colour":  # pragma: no cover (these always take the timeline)
            msg = f"preset {part.preset!r} is compiled by the timeline"
            raise AssertionError(msg)
    return f"@keyframes {name}{{{frames}}}", f"animation:{use}"


def _draw_fill(name: str, part: AnimPart, length: float) -> tuple[str, str]:
    """Outline draws, the fill fades in, the outline fades out: three animations on one element, ending on the still."""
    ease = part.ease or EASE_DEFAULT["draw-in"]
    keyframes = (
        f"@keyframes {name}d{{from{{stroke-dasharray:1;stroke-dashoffset:1;stroke-opacity:1}}"
        "to{stroke-dasharray:1;stroke-dashoffset:0;stroke-opacity:1}}"
        f"@keyframes {name}f{{from{{fill-opacity:0}}to{{fill-opacity:1}}}}"
        f"@keyframes {name}o{{from{{stroke-opacity:1}}to{{stroke-opacity:0}}}}"
    )
    easing = (ease, "ease-out", "linear")
    uses = [
        f"{name}{suffix} {_n(share * length)}s {curve} {_n(part.start + at * length)}s both"
        for suffix, curve, (at, share) in zip("dfo", easing, DRAW_FILL_STEPS, strict=True)
    ]
    return keyframes, "animation:" + ",".join(uses)


def _idle_spin(name: str, part: AnimPart, length: float) -> tuple[str, str]:
    sign = -1 if part.direction == "ccw" else 1
    speed = part.speed or 1.0
    up = part.spin_up or 0.0
    reach = sign * speed * up / 2 * 360
    delay = part.start
    frames = f"@keyframes {name}{{from{{transform:rotate(0deg)}}to{{transform:rotate({_n(reach)}deg)}}}}"
    frames += f"@keyframes {name}i{{from{{transform:rotate({_n(reach)}deg)}}to{{transform:rotate({_n(reach + sign * 360)}deg)}}}}"
    parts: list[str] = []
    if up:
        parts.append(f"{name} {_n(up)}s {EASE_IN_QUAD} {_n(delay)}s both")
    parts.append(f"{name}i {_n(1 / speed)}s linear {_n(delay + up)}s infinite both")
    _ = length
    return frames, "animation:" + ",".join(parts)


def _target_css(
    target: str, animation: Animation, master: str, suffix: str, rule: str
) -> tuple[str, list[str]]:
    """The keyframes and the one `animation:` rule of a target, for `rule` (the target or its replay selectors)."""
    chosen = [(i, p) for i, p in enumerate(animation.parts) if p.target == target]
    keyframes: list[str] = []
    uses: list[str] = []
    for index, part in chosen:
        if part.preset not in TIMELINE_CHANNELS:
            frames, use = _part_css(index, part, animation.duration, suffix)
            keyframes.append(frames)
            uses.append(use.removeprefix("animation:"))
    paints = _paints(master, target)
    own = paints[0] if paints else {}
    frames, more = timeline.compile_target(
        [p for _, p in chosen],
        animation.duration,
        own,
        name=f"bk{chosen[0][0]}{suffix}",
        loop=animation.loop,
    )
    return "".join(keyframes) + frames, [f"{rule}{{animation:{','.join(uses + more)}}}"]


def _timeline_css(animation: Animation, master: str) -> str:
    """The stylesheet of an animation with a shared timeline: one `animation:` list per target."""
    base: list[str] = []
    replay: list[str] = []
    origins = [
        f"{p.target}{{{_origin(p)}}}"
        for p in animation.parts
        if p.preset in {"settle-rotate", "spin", "pulse"}
    ]
    for target in dict.fromkeys(p.target for p in animation.parts):
        keyframes, rules = _target_css(target, animation, master, "", target)
        base.append(keyframes + "".join(rules))
        if animation.replay:
            selectors = ",".join(f"svg:{mode} {target}" for mode in animation.replay)
            keyframes, rules = _target_css(target, animation, master, "r", selectors)
            replay.append(keyframes + "".join(rules))
    return "@media (prefers-reduced-motion:no-preference){" + "".join(origins + base + replay) + "}"


def css(animation: Animation, master: str = "") -> str:
    """The whole stylesheet: origins, keyframes, rules, and the replay copies for hover and focus.

    `master` gives `colour` parts the element's own paint.
    """
    if animation.uses_timeline:
        return _timeline_css(animation, master)
    base: list[str] = []
    replay: list[str] = []
    origins: list[str] = []
    for index, part in enumerate(animation.parts):
        keyframes, use = _part_css(index, part, animation.duration, "")
        base.append(f"{keyframes}{part.target}{{{use}}}")
        if part.preset in {"settle-rotate", "spin", "pulse"}:
            origins.append(f"{part.target}{{{_origin(part)}}}")
        if animation.replay:
            copy_keyframes, copy_use = _part_css(index, part, animation.duration, "r")
            rules = ",".join(f"svg:{mode} {part.target}" for mode in animation.replay)
            replay.append(f"{copy_keyframes}{rules}{{{copy_use}}}")
    return "@media (prefers-reduced-motion:no-preference){" + "".join(origins + base + replay) + "}"


def _inject_path_length(text: str, selectors: Iterable[str]) -> str:
    wanted = list(selectors)

    def add(match: re.Match[str]) -> str:
        attrs = match.group("attrs")
        if match.group("name") not in DRAWABLE or "pathLength" in attrs:
            return match.group(0)
        if not any(_matches(attrs, selector) for selector in wanted):
            return match.group(0)
        return f'<{match.group("name")}{attrs} pathLength="1"{match.group("close")}>'

    return _TAG.sub(add, text)


def motion_css(animation: Animation, master: str) -> str:
    """The rules inside the `no-preference` block, without the replay copies."""
    sheet = css(animation.model_copy(update={"replay": []}), master)
    return sheet.partition("{")[2].removesuffix("}")


def still_css(animation: Animation, master: str) -> str:
    """The rules that show the chosen `still` frame; empty when the master is the still."""
    if animation.still is None:
        return ""
    time = animation.duration if animation.still == "end" else animation.still
    return still.static_rules(motion_css(animation, master), time)


def prepare(master: str, animation: Animation) -> str:
    """The master with what the draw presets need on its shapes."""
    return _inject_path_length(master, [p.target for p in animation.parts if p.preset in DRAW_PRESETS])


def with_style(svg: str, rules: str) -> str:
    """`svg` with a `<style>` as its first child."""
    opened = _SVG_OPEN.search(svg)
    if opened is None:
        return svg
    return f"{svg[: opened.end()]}<style>{rules}</style>{svg[opened.end() :]}"


def render(master: str, animation: Animation) -> str:
    """The animated SVG for a master. Deterministic; the master is not changed on disk."""
    text = prepare(master, animation)
    style = f"<style>{still_css(animation, master)}{css(animation, master)}</style>"
    opened = _SVG_OPEN.search(text)
    if opened is None:
        return text
    tag = opened.group(0)
    if "focus" in animation.replay and "tabindex" not in tag:
        tag = tag.removesuffix(">") + ' tabindex="0">'
    return text[: opened.start()] + tag + style + text[opened.end() :]


def _opacity_only(block: str, text: str) -> bool:
    """True when every animation a reduce block starts changes only `opacity` (a fade or pulse, not motion)."""
    names = re.findall(r"(?<![\w-])animation(?:-name)?\s*:\s*([A-Za-z_][\w-]*)", block)
    if not names:
        return False
    for name in names:
        body = re.search(rf"@keyframes\s+{re.escape(name)}\s*\{{((?:[^{{}}]|\{{[^{{}}]*\}})*)\}}", text)
        if body is None:
            return False
        props = re.findall(r"([\w-]+)\s*:", " ".join(re.findall(r"\{([^{}]*)\}", body.group(1))))
        if not props or set(props) != {"opacity"}:
            return False
    return True


def unguarded_animation(text: str) -> bool:
    """True when CSS animation is declared outside `prefers-reduced-motion: no-preference` (or a reduce reset)."""
    rest = text
    reset = False
    while (found := _REDUCED_BLOCK.search(rest)) is not None:
        depth, end = 1, found.end()
        while end < len(rest) and depth:
            depth += {"{": 1, "}": -1}.get(rest[end], 0)
            end += 1
        block = rest[found.end() : end - 1]
        rest = rest[: found.start()] + rest[end:]
        if found.group("mode") == "reduce":
            if re.search(r"animation(?:-name)?\s*:\s*none", block):
                reset = True
            elif not _opacity_only(block, text):
                rest += block
    stripped = re.sub(r"@keyframes\s+[\w-]+\s*\{(?:[^{}]|\{[^{}]*\})*\}", "", rest)
    return bool(re.search(r"(?<![\w-])animation(?:-name)?\s*:", stripped)) and not reset


def loader(defaults: Mapping[str, Sequence[str]]) -> str:
    """The small script that replays animated `<img>` marks on hover or focus (an `<img>` cannot be hovered inside)."""
    return (
        '/* Replays brand animations shown with <img data-brandforge-anim="id">. Does nothing under reduced motion. */\n'
        "(function () {\n"
        '  "use strict";\n'
        f"  var DEFAULTS = {json.dumps(defaults, sort_keys=True)};\n"
        '  var reduce = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)");\n'
        "  function init(img) {\n"
        "    if (reduce && reduce.matches) { return; }\n"
        '    var attr = img.getAttribute("data-brandforge-replay");\n'
        '    var modes = attr !== null ? attr.split(/\\s+/) : (DEFAULTS[img.getAttribute("data-brandforge-anim")] || []);\n'
        '    var base = (img.getAttribute("src") || "").split("?")[0];\n'
        "    var count = 0;\n"
        '    function replay() { count += 1; img.setAttribute("src", base + "?r=" + count); }\n'
        '    if (modes.indexOf("hover") >= 0) { img.addEventListener("pointerenter", replay); }\n'
        '    if (modes.indexOf("focus") >= 0) {\n'
        '      if (!img.hasAttribute("tabindex")) { img.tabIndex = 0; }\n'
        '      img.addEventListener("focus", replay);\n'
        "    }\n"
        "  }\n"
        "  function start() {\n"
        '    Array.prototype.forEach.call(document.querySelectorAll("img[data-brandforge-anim]"), init);\n'
        "  }\n"
        '  if (document.readyState === "loading") { document.addEventListener("DOMContentLoaded", start); }\n'
        "  else { start(); }\n"
        "})();\n"
    )
