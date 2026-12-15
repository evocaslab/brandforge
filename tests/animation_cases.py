"""Animations, stylesheets and timelines for `animation`, `still` and `timeline`, as vectors the Rust port must match.

Every text is what Python answers; floats go in as `repr` strings. Where Python raises, the vector says
`{"error": true}` (the Rust port only has to refuse the same input). All names are synthetic.
"""

import json
import random
from collections.abc import Callable, Mapping
from pathlib import Path
from typing import cast

import yaml
from pydantic import ValidationError

from brandforge import animation, still, timeline
from brandforge.config import Animation, AnimPart

ROOT = Path(__file__).parent.parent
EXAMPLES = ROOT / "examples" / "motion"

DRAW_MASTER = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">'
    '<path id="a" d="M4 4L40 40" fill="none" stroke="#0F766E" stroke-width="4"/>'
    '<circle class="dot" cx="20" cy="20" r="6" fill="#B45309"/>'
    '<rect id="r" x="30" y="30" width="20" height="20" fill="#FFFFFF" stroke="#10231F"/>'
    '<g id="g"><path class="dot" d="M0 0L9 9" stroke="#abc"/><line id="l" x1="0" y1="0" x2="5" y2="5" stroke="#000"/>'
    "</g>"
    '<polygon id="p" points="1,1 5,1 3,5" fill="#7C3AED" stroke="#7C3AED"/>'
    '<ellipse class="dot" id="e" rx="3" ry="2" stroke="red" fill="none" pathLength="2"/>'
    "</svg>"
)
MASTERS = (
    (EXAMPLES / "master.svg").read_text(encoding="utf-8"),
    DRAW_MASTER,
    "<svg>no shapes</svg>",
    '<svg viewBox="0 0 8 8"><use href="#x"/><text id="a">x</text></svg>',
    "no svg at all #a",
)

ASSETS: list[dict[str, object]] = yaml.safe_load((EXAMPLES / "assets.yaml").read_text(encoding="utf-8"))


def _part(target: str, preset: str, **extra: object) -> dict[str, object]:
    return {"target": target, "preset": preset, **extra}


def _anim(*parts: Mapping[str, object], duration: float = 2, **extra: object) -> dict[str, object]:
    return {"duration": duration, "parts": list(parts), **extra}


HAND = (
    _anim(_part("#a", "draw-in")),
    _anim(_part("#a", "draw-in", start=0.2, duration=0.8, ease="ease-in-out")),
    _anim(_part("#a", "draw-fill", duration=1.2), _part(".dot", "draw-in", start=0.5)),
    _anim(_part("#r", "draw-fill"), _part("#p", "draw-fill", start=1, duration=0.5, ease="linear")),
    _anim(_part("#a", "settle-rotate")),
    _anim(_part("#a", "settle-rotate", from_angle=45, origin=[10, 10], start=0.3), replay=["hover", "focus"]),
    _anim(_part("#g", "spin", speed=0.5)),
    _anim(_part("#g", "spin", speed=1.5, direction="ccw", spin_up=0.4, settle=0.6), still=1.1),
    _anim(_part("#g", "spin", speed=1, end="idle", spin_up=0.5, origin=[3, 4.5]), replay=["hover"]),
    _anim(_part("#g", "spin", speed=2, end="settle", settle=0), still="end"),
    _anim(_part(".dot", "pulse"), replay=["focus"]),
    _anim(_part(".dot", "pulse", count=3, scale=1.5, duration=0.9, origin=[1, 1]), still=0),
    _anim(_part("#a", "fade")),
    _anim(_part("#a", "fade", start=0.5, duration=0.5, opacity=0.25)),
    _anim(_part("#a", "fade", opacity=0.5, back=True, start=0.2, duration=1), loop=True),
    _anim(_part("#a", "fade"), _part("#a", "fade-out", start=1.5, duration=0.4), still="end"),
    _anim(_part("#a", "fade-out", opacity=0.3), still=0.7),
    _anim(_part("#a", "slide", from_offset=[-10, 5]), still=0.4),
    _anim(_part("#a", "slide", to_offset=[3.333333, -2.5], back=True, duration=0.7, start=0.1), loop=True),
    _anim(
        _part(
            "#a", "slide", from_offset=[1, 2], to_offset=[7, 8], start=0.5, ease="cubic-bezier(.3,1.5,.6,1)"
        )
    ),
    _anim(_part("#a", "colour", from_colour="#aabbcc"), still="end"),
    _anim(
        _part("#r", "colour", to_colour="#FF0000", from_colour="#0000FF", start=0.3, duration=0.9), still=0.75
    ),
    _anim(
        _part(".dot", "colour", to_colour="#112233"), _part("#a", "colour", from_colour="#ffffff", back=True)
    ),
    _anim(
        _part("#a", "fade"),
        _part("#a", "slide", from_offset=[0, -8]),
        _part("#r", "colour", from_colour="#FFFFFF", to_colour="#000000", start=1),
        _part("#a", "fade-out", start=1.2, duration=0.5),
        loop=True,
        duration=3,
    ),
    _anim(_part("#a", "fade"), _part("#a", "fade-out", start=1, duration=0.3), duration=30, still=15),
    _anim(_part("#missing", "fade"), _part("#a", "draw-in"), _part(".nope", "pulse")),
    _anim(_part("#a", "draw-in"), _part("#a", "draw-in", start=0.5), replay=["hover"]),
    _anim(
        _part("#a", "colour", to_colour="#ff00ff", duration=0.5),
        _part("#a", "colour", from_colour="#00ff00", start=0.2),
    ),
    _anim(_part("#a", "fade", start=0.3, duration=0.2), _part("#a", "fade", start=0.4, duration=0.3)),
    _anim(_part("#a", "fade-out", start=1.9, duration=1)),
    _anim(
        _part("#a", "pulse", count=2),
        _part("#g", "spin", speed=0.25),
        _part("#r", "draw-fill"),
        still=1.6,
        replay=["hover", "focus"],
    ),
)


def _valid(declared: Mapping[str, object]) -> Animation | None:
    try:
        return Animation.model_validate(declared)
    except ValidationError:
        return None


def _animations() -> list[Animation]:
    declared: list[Mapping[str, object]] = [
        *(cast("Mapping[str, object]", asset["animation"]) for asset in ASSETS if "animation" in asset),
        *HAND,
    ]
    return [built for built in map(_valid, declared) if built is not None]


def _dump(model: Animation | AnimPart) -> dict[str, object]:
    return model.model_dump(mode="json", exclude_none=True, by_alias=True)


def _outcome(function: Callable[[], object]) -> dict[str, object]:
    try:
        return {"ok": function()}
    except ValueError, KeyError, IndexError, AssertionError, ZeroDivisionError:
        return {"error": True}


def _animation_cases() -> list[dict[str, object]]:
    cases: list[dict[str, object]] = []
    for built in _animations():
        for index, master in enumerate(MASTERS[:3]):
            found = animation.problems(master, built)
            case: dict[str, object] = {"master": index, "animation": _dump(built), "problems": found}
            if not found:
                case["css"] = _outcome(lambda b=built, m=master: animation.css(b, m))
                case["motion_css"] = _outcome(lambda b=built, m=master: animation.motion_css(b, m))
                case["still_css"] = _outcome(lambda b=built, m=master: animation.still_css(b, m))
                case["prepare"] = animation.prepare(master, built)
                case["render"] = _outcome(lambda b=built, m=master: animation.render(m, b))
            cases.append(case)
    return cases


def _styled_cases() -> list[dict[str, object]]:
    """Every master and animation together, problems or not: `prepare`, `css` and `render` take what they are given."""
    return [
        {
            "master": index,
            "animation": _dump(built),
            "css": _outcome(lambda b=built, m=master: animation.css(b, m)),
            "prepare": animation.prepare(master, built),
            "render": _outcome(lambda b=built, m=master: animation.render(m, b)),
        }
        for built in _animations()[::10]
        for index, master in enumerate(MASTERS)
    ]


def _times(total: float) -> list[float]:
    return [0.0, total * 0.5, total * 0.777, total * 1.5]


def _still_pairs() -> list[tuple[str, float]]:
    pairs = [(sheet, time) for sheet in HAND_CSS for time in STILL_TIMES]
    for built in _animations()[::2]:
        draws = built.parts[0].target.startswith(("#a", ".dot", "#g", "#r", "#p"))
        sheet = animation.motion_css(built, DRAW_MASTER if draws else MASTERS[0])
        pairs.extend((sheet, time) for time in _times(built.duration))
    return pairs


def _still_vectors() -> dict[str, object]:
    """Each stylesheet once, and the times it is asked at."""
    pairs = _still_pairs()
    sheets = list(dict.fromkeys(sheet for sheet, _ in pairs))
    return {
        "sheets": sheets,
        "cases": [
            {
                "sheet": sheets.index(sheet),
                "time": repr(time),
                "static": _outcome(lambda s=sheet, t=time: still.static_rules(s, t)),
                "freeze": _outcome(lambda s=sheet, t=time: still.freeze(s, t)),
            }
            for sheet, time in pairs
        ],
    }


def _kf(name: str, *frames: str) -> str:
    return f"@keyframes {name}{{{''.join(frames)}}}"


# Stylesheets as `animation.css` writes them, and the ways a hand-written one differs from it.
HAND_CSS = (
    "",
    "#a{opacity:1}",
    _kf("a0", "from{opacity:0}", "to{opacity:1}") + "#a{animation:a0 1s linear both}",
    _kf("a0", "0%{opacity:0}", "50%{opacity:.5}", "100%{opacity:1}")
    + "#a{animation:a0 2s ease-in 0.5s both}",
    _kf("a0", "from{opacity:0}", "to{opacity:1}") + "#a{animation:a0 1s steps(4) both}",
    _kf("a0", "from{opacity:0}", "to{opacity:1}") + "#a{animation:a0 1s steps(4,start) both}",
    _kf("a0", "from{opacity:0}", "to{opacity:1}") + "#a{animation:a0 1s steps(3,jump-none) both}",
    _kf("a0", "from{opacity:0}", "to{opacity:1}") + "#a{animation:a0 1s step-start both}",
    _kf("a0", "from{opacity:0}", "to{opacity:1}") + "#a{animation:a0 1s step-end both}",
    _kf("a0", "from{opacity:0}", "to{opacity:1}") + "#a{animation:a0 1s cubic-bezier(.3,1.5,.6,1) both}",
    _kf("a0", "from{opacity:0}", "to{opacity:1}") + "#a{animation:a0 1s cubic-bezier(1,-2,0,3) both}",
    _kf("a0", "from{opacity:0}", "to{opacity:1}") + "#a{animation:a0 1s cubic-bezier(0,0,0,0) both}",
    _kf("a0", "from{opacity:0}", "to{opacity:1}") + "#a{animation:a0 1s ease 1s infinite both}",
    _kf("a0", "from{opacity:0}", "to{opacity:1}") + "#a{animation:a0 1s ease-out -0.5s 3 both}",
    _kf("a0", "from{opacity:0}", "to{opacity:1}") + "#a{animation:a0 0.5s bogus both}",
    _kf("a0", "from{opacity:0}", "to{opacity:1}") + "#a{animation:b0 1s linear both}",
    _kf("a0", "from{opacity:0}", "to{opacity:1}") + "#a{animation:a0 0s linear both}",
    _kf("a0", "from{fill:#000000}", "to{fill:#FFFFFF}") + "#a{animation:a0 1s linear both}",
    _kf("a0", "from{fill:#abc}", "to{fill:#123456}") + "#a{animation:a0 1s ease-in-out both}",
    _kf("a0", "from{fill:#fff;stroke:#000}", "to{fill:#000;stroke:#fff}") + "#a{animation:a0 3s linear both}",
    _kf("a0", "from{fill:#FFFFFF}", "to{fill:#fffffg}") + "#a{animation:a0 1s linear both}",
    _kf("a0", "from{fill:red}", "to{fill:blue}") + "#a{animation:a0 1s linear both}",
    _kf("a0", "from{translate:0px 0px}", "to{translate:10px -4.5px}") + "#a{animation:a0 1s ease-out both}",
    _kf("a0", "from{transform:rotate(-30deg)}", "to{transform:rotate(0deg)}")
    + "#a{transform-origin:10px 10px}#a{animation:a0 1s linear both}",
    _kf("a0", "from{transform:rotate(0deg)}", "to{transform:rotate(360deg)}")
    + "#a{transform-box:fill-box;transform-origin:center}#a{animation:a0 2s linear infinite both}",
    _kf("a0", "from{stroke-dashoffset:1}", "to{stroke-dashoffset:0}")
    + "#a,#b{animation:a0 1s ease-out both}",
    _kf("a0", "from{opacity:0}", "to{opacity:1}")
    + _kf("b0", "from{fill:#000000}", "to{fill:#FFFFFF}")
    + "#a{animation:a0 1s linear both,b0 2s linear 0.5s both}",
    _kf("a0", "from{opacity:0}", "to{opacity:1}")
    + "#a{animation:a0 1s linear both}#a{animation:a0 2s linear both}",
    _kf(
        "a0",
        "0%{opacity:0;animation-timing-function:ease-in}",
        "40%{opacity:1}",
        "40.01%{opacity:.2}",
        "100%{opacity:.8}",
    )
    + "#a{animation:a0 4s linear both}",
    _kf("a0", "0%{opacity:0}", "100%{opacity:1}") + "#a{animation:a0 4s linear both}.b{opacity:1}",
    _kf("a0", "0%{opacity:.123456789}", "100%{opacity:1e2}") + "#a{animation:a0 4s linear both}",
    _kf("a0", "0%{width:-1.5px}", "100%{width:.5px}") + "#a{animation:a0 4s linear both}",
    _kf("a0", "0%{opacity:0}", "100%{opacity:1}") + "@media (x){#a{animation:a0 4s linear both}}",
    "#a{animation:a0 1s linear both}",
    "@keyframes a0{from{opacity:0}to{opacity:1}",
    "@keyframes a0 {from{opacity:0}to{opacity:1}}#a{animation:a0 1s linear both}",
    "@keyframes a-b_1{from{opacity:0}to{opacity:1}}#a{animation:a-b_1 1s linear both}",
    _kf("a0", "from{opacity:0}", "to{opacity:1}")
    + "#a{animation:a0 1s linear both}\n#b{animation:a0 2s linear both}",
    _kf("a0", "from{opacity:0}", "to{opacity:1}") + "#a{animation:a0 1.5s linear 0.25s 2 both}",
    _kf("a0", "from{opacity:0}", "to{opacity:1}") + "#a{animation:a0 1s ease 0.1s both paused}",
    _kf("a0", "from{opacity:0}", "to{opacity:1}") + "#a{animation:a0 1s ease -1s infinite both}",
    "é{animation:é 1s linear both}@keyframes é{from{opacity:0}to{opacity:1}}",
)

STILL_TIMES = (0.0, 0.25, 1.0, 2.0, 2.75, 10.0, -1.0)


NUM_VALUES = (
    0.0,
    -0.0,
    1.0,
    -1.0,
    0.5,
    0.00004,
    -0.00004,
    0.00005,
    0.00015,
    0.12345,
    0.99995,
    1.00005,
    2.5,
    33.333333,
    66.66666666,
    100.0,
    1e-9,
    12345678.9,
    -12345.00004,
    1e21,
    3.0000499,
    0.00006,
    0.00025,
    0.00035,
    1.23455,
)


def _random_part(rng: random.Random) -> AnimPart:
    preset = rng.choice(["fade", "fade-out", "slide", "colour"])
    extra: dict[str, object] = {"start": round(rng.uniform(0, 4), rng.choice([1, 2, 3]))}
    if rng.random() < 0.7:
        extra["duration"] = round(rng.uniform(0.05, 3), rng.choice([1, 2, 3]))
    if rng.random() < 0.3:
        extra["ease"] = rng.choice(["linear", "ease-in", "cubic-bezier(.3,1.5,.6,1)", "steps(3)"])
    if rng.random() < 0.3:
        extra["back"] = rng.random() < 0.7
    if preset in {"fade", "fade-out"} and rng.random() < 0.5:
        extra["opacity"] = round(rng.random(), 2)
    if preset == "slide":
        _random_offsets(rng, extra)
    if preset == "colour":
        _random_colours(rng, extra)
    return AnimPart.model_validate({"target": "#a", "preset": preset, **extra})


def _random_offsets(rng: random.Random, extra: dict[str, object]) -> None:
    if rng.random() < 0.7:
        extra["from_offset"] = [round(rng.uniform(-30, 30), 2), round(rng.uniform(-30, 30), 3)]
    if rng.random() < 0.7 or "from_offset" not in extra:
        extra["to_offset"] = [round(rng.uniform(-30, 30), 1), round(rng.uniform(-30, 30), 4)]


def _random_colours(rng: random.Random, extra: dict[str, object]) -> None:
    palette = ["#aabbcc", "#0F766E", "#FFFFFF", "#b45309", "#112233"]
    if rng.random() < 0.7:
        extra["from_colour"] = rng.choice(palette)
    if rng.random() < 0.7 or "from_colour" not in extra:
        extra["to_colour"] = rng.choice(palette)


def _random_parts(rng: random.Random) -> list[AnimPart]:
    return [_random_part(rng) for _ in range(rng.randint(1, 5))]


def _compile_cases() -> list[dict[str, object]]:
    rng = random.Random(20261215)  # noqa: S311
    paints: tuple[dict[str, str], ...] = (
        {},
        {"fill": "#0F766E"},
        {"stroke": "#10231F"},
        {"fill": "#FFFFFF", "stroke": "#000000"},
    )
    cases: list[dict[str, object]] = []
    for _ in range(70):
        parts = _random_parts(rng)
        total = round(rng.uniform(0.5, 8), rng.choice([0, 1, 2, 3]))
        own = rng.choice(paints)
        loop = rng.random() < 0.3
        cases.append(
            {
                "parts": [_dump(part) for part in parts],
                "total": repr(total),
                "own": list(own.items()),
                "loop": loop,
                "result": _outcome(
                    lambda p=parts, t=total, o=own, lp=loop: list(
                        timeline.compile_target(p, t, o, name="n", loop=lp)
                    )
                ),
            }
        )
    return cases


TAG_TEXTS = (
    '<path id="a" d="M0 0"/><circle class="dot x" r="1"/>',
    '<g id="ab"><rect id="a"/></g><rect id="a" /><rect data-id="a"/>',
    '<rect class="dot"/><rect class="dotty"/><rect class="x dot"/><rect class=\'dot\'/><rect  class = "dot" />',
    '<rect id=a/><rect id="a b"/><rect id="A"/><rect ID="a"/>',
    '<a:b id="a"/><svg:rect id="a"></svg:rect><1 id="a"/>',
    '<rect id="a"<rect id="a"/>',
    '<rect\nid="a"\n/>',
    '<rect xlink:id="a"/><rect x-id="a"/><rect _id="a"/><rect é="1" id="a"/>',
    "no tags",
    "",
)
SELECTORS = ("#a", ".dot", "#ab", ".x", "#é", "#a-b", "#missing", ".a.b", "#A")

LOADER_DEFAULTS: tuple[dict[str, list[str]], ...] = (
    {},
    {"logo": ["hover"]},
    {"logo": ["hover", "focus"], "bot": [], 'a"b': ["x"], "é": ["ü"]},
)

UNGUARDED = (
    "",
    "a{color:red}",
    "#a{animation:a0 1s linear both}",
    "@media (prefers-reduced-motion:no-preference){#a{animation:a0 1s linear both}}",
    "@media (prefers-reduced-motion: no-preference) {#a{animation-name:x}}",
    "@media (prefers-reduced-motion:no-preference){#a{animation:a0 1s linear both}}#b{animation:b 1s}",
    "@media (prefers-reduced-motion:no-preference){#a{animation:a0 1s}}@media (prefers-reduced-motion:reduce){*{animation:none}}",
    "@media (prefers-reduced-motion:reduce){*{animation:none!important}}#a{animation:a 1s}",
    "@media (prefers-reduced-motion:reduce){#a{opacity:1}}",
    "@media (prefers-reduced-motion:reduce){#a{animation:none}}",
    "@media (prefers-reduced-motion:reduce){#a{animation:a0 1s}}",
    "@keyframes a0{from{opacity:0}to{opacity:1}}",
    "@keyframes a0{from{opacity:0}to{opacity:1}}#a{animation:a0 1s}",
    "@keyframes animation{from{opacity:0}}",
    "#a{-webkit-animation:x 1s}",
    "#a{my-animation:x 1s}",
    "#a{animation-name : x}",
    "#a{animation-delay:1s}",
    "@media (min-width:1px){#a{animation:x}}",
    "@media (prefers-reduced-motion:no-preference){@keyframes q{from{opacity:0}}#a{animation:q 1s}}",
    "<style>@media (prefers-reduced-motion:no-preference){#a{animation:a0 1s linear both}}</style>",
    '<svg><style>@media (prefers-reduced-motion:no-preference){#a{opacity:0}}</style><path style="animation:x 1s"/></svg>',
)


def _guard_cases() -> list[dict[str, object]]:
    texts = [
        "" if animation.problems(master, built) else animation.render(master, built)
        for built in _animations()[::2]
        for master in (MASTERS[0], DRAW_MASTER)
    ]
    texts[:0] = UNGUARDED
    return [{"text": text, "result": animation.unguarded_animation(text)} for text in texts]


def animation_vectors() -> str:
    document = {
        "masters": list(MASTERS),
        "loader_file": animation.LOADER_FILE,
        "num": [[repr(value), timeline.num(value)] for value in NUM_VALUES],
        "compile_target": _compile_cases(),
        "animations": _animation_cases(),
        "styled": _styled_cases(),
        "still": _still_vectors(),
        "target_tags": [
            {"text": text, "selector": selector, "result": animation.target_tags(text, selector)}
            for text in (*TAG_TEXTS, *MASTERS)
            for selector in SELECTORS
        ],
        "with_style": [
            {"svg": svg, "rules": rules, "result": animation.with_style(svg, rules)}
            for svg in (*MASTERS, '<svg\nviewBox="0"/>', "<svgx>", "<svg a='>'>x</svg>")
            for rules in ("", "#a{opacity:1}")
        ],
        "unguarded": _guard_cases(),
        "loader": [
            {"defaults": defaults, "result": animation.loader(defaults)} for defaults in LOADER_DEFAULTS
        ],
    }
    return json.dumps(document, indent=1) + "\n"
