"""SVG texts and paths for `svgtools`: what Python answers, as vectors the Rust port must match byte for byte.

Floats are written as `repr` strings, so they compare to the bit.
"""

import json
import random
from collections.abc import Callable
from pathlib import Path
from xml.etree.ElementTree import Element, ParseError

from defusedxml import EntitiesForbidden

from brandforge import svgtools

ROOT = Path(__file__).parent.parent
MASTER_DIRS = (ROOT / "src" / "brandforge" / "templates" / "init", ROOT / "tests" / "golden" / "sample-kit")

NS = 'xmlns="http://www.w3.org/2000/svg"'


def _svg(body: str, attributes: str = 'viewBox="0 0 100 100"') -> str:
    return f"<svg {NS} {attributes}>{body}</svg>"


MAPPING = {"#0F766E": "#5EEAD4", "#FFFFFF": "#10231F", "#AABBCC": "#000000", "#B45309": "#FDBA74"}

HEXES = ("#abc", "abc", "##aBc", "#0f766e", "#12345", "#", "", "#ß1", "#abcd")

TEXTS = (
    # colours: properties, quoting, lengths, neighbours
    '<svg viewBox="0 0 4 4"><rect fill="#0f766e" stroke=\'#FFF\'/></svg>',
    "a{fill:#abc;stroke : #AABBCC ;stop-color:#0F766E;flood-color:#fff;color:#000}",
    'data-fill="#0f766e" xfill="#fff" -color: #fff éfill="#abc" ²fill="#abc" \u0301fill="#abc"',
    'fill="#abcd" fill="#abcde" fill="#abcdef0" fill="#abcdefg" fill="#abc_" fill="#abc-d" fill="#abc."',
    "fill=#abc fill= ' #abc ' fill\n=\n\"#abc\" fill\x1c:\x1f#abc fill\xa0:\u2003#abc",
    "stop-color:#123456 my-stop-color:#123456 background-color:#fff colorfill=#fff",
    'fill="red" stroke="rgb(1, 2, 3)" color:hsla(1,2%,3%,.5) fill="url(#g)" stroke="url(#g)x" fill="url("',
    'fill="none" stroke="currentColor" color="TRANSPARENT" fill="inherit" stroke="context-fill"',
    'fill="context-stroke" fill="redd(" fill="red2" fill="red_" fill="redé" fill="#123456789" fill="#12345678"',
    "fill: var(--x); stroke: Rgb(0,0,0); fill: url(a)b; fill: rgba(0 0 0); fill:#12; flood-color: hsl()",
    '<svg viewBox="0 0 4 4"><path fill="#0f766e" stroke="#ffffff"/></svg>',
    '<svg:svg/><svgx fill="#B45309"><svg-a fill=\'#B45309\' stroke="#B45309">',
    '<svg fill="#aabbcc"',
    'no tag fill="#aabbcc"',
    "<svg><path fill='#0f766e'/><style>.a{fill:#0f766e}</style></svg>",
    # safety
    _svg("<image href=\"https://example.com/a.png\"/><a xlink:href='other.svg'/>"),
    _svg('<use href="#a"/><use href="data:image/png;base64,AA"/><use href=""/>'),
    '<a xmlns:x="http://example.com/ns" xmlns = \'https://example.com/n\'>see http://example.com/x) "y"</a>',
    'axlink:href="x.svg" ahref="y.svg" -href="z.svg" éhref="w.svg" href = "it\'s"',
    'href="a\nb\tc\\d" href="e\xa0f\u200bg\x07h\x7f \U000e0001 é" href=\'"q"\'',
    "http:// https://a<b http://c'd https://e\x1cf http://g\xa0h http://i\u200bj",
    "@import url(x.css); @imports @IMPORT @import_",
    "<SCRIPT>x</SCRIPT> <ForeignObject/>",
    "<scrİpt> <foreıgnobject >",
    "<scripts> <foreignObjects> < script",
    # animation
    "<animate/>",
    "<animateTransform attributeName='x'/>",
    "<animateMotion>",
    "<set attributeName='x'/>",
    "<settings/> <animated/> <animateColor/>",
    "@keyframes a {}",
    "a{animation : x 1s}",
    "a{animation-name: x} @media (prefers-reduced-motion: reduce) {}",
)

PARSE = (
    _svg('<g id="a" data-x="1&#10;2\n3&amp;"><title>t &lt; u</title><!-- c --><?p i?></g>'),
    '<?xml version="1.0" encoding="ISO-8859-1"?><svg xmlns="http://www.w3.org/2000/svg"/>',
    "\ufeff<svg/>",
    '<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd"><svg/>',
    '<!DOCTYPE svg [<!ELEMENT svg ANY><!-- <!ENTITY a "b"> -->]><svg/>',
    '<!DOCTYPE svg SYSTEM "a>[<!ENTITY x" [ ]><svg/>',
    '<!-- <!DOCTYPE svg [<!ENTITY a "b">]> --><svg/>',
    '<!DOCTYPE svg [<!ENTITY a "b">]><svg>&a;</svg>',
    '<?xml version="1.0"?>\n<!-- c --><!DOCTYPE svg [\n<!ENTITY % p SYSTEM "x">\n]><svg/>',
    '<svg xmlns:x="urn:x" x:viewBox="0 0 1 1" viewBox="0 0 2 2" xml:space="preserve"><x:rect/></svg>',
    '<a:svg xmlns:a="urn:a"><b/></a:svg>',
    '<svg viewBox="a\r\nb\tc"/>',
    "",
    "  ",
    "<svg>",
    "<svg></g>",
    "<svg/><svg/>",
    "<svg a='1' a='2'/>",
    "<svg><a:b/></svg>",
    "<svg>&nbsp;</svg>",
    "<svg>a & b</svg>",
    "<svg a='<'/>",
    "<svg a=1/>",
    "<svg><!-- a -- b --></svg>",
    " <?xml version='1.0'?><svg/>",
    "<svg/>junk",
    "<svg>\x01</svg>",
    "<svg>]]></svg>",
)

VIEW_BOXES = (
    "0 0 24 24",
    "-1.5,-2,3e2,.5",
    "0 0 1. +2",
    "0 0 10",
    "0 0 10 10 10",
    "a 0 b 0 c 1 d 1",
    "0 0 ١٢ १",
    "0 0 1e999 4",
    "",
)

LOCAL = ("svg", "{http://www.w3.org/2000/svg}rect", "{a}{b}c", "x}y", "a:b")

COMPOSE = (
    (_svg('<circle cx="50" cy="50" r="40"/>'), "#0F766E", 0.7, 512),
    (_svg("<g/>", 'viewBox="-1.5 0 1e-7 1234567"'), "#fff", 1 / 3, 512),
    (_svg("<g/>"), "url(#x)", 1.25, 1000),
    (_svg("<g/>"), "#000000", 0.0, 0),
    ("<svg viewBox='0 0 1 1'><!-- </svg> --><g/></svg>", "#000", 0.5, 100),
    ("<!-- <svg> --><svg viewBox='0 0 1 1'><g/></svg>", "#000", 0.5, 100),
    ("<!-- </svg> --><svg viewBox='0 0 1 1'/>", "#000", 0.5, 100),
    ("<svg viewBox='0 0 1 1'/>", "#000", 0.5, 100),
    ("<svg viewBox='0 0 1 1' data-a='>'><g/></svg>", "#000", 0.5, 100),
    ("<svg><g/></svg>", "#000", 0.5, 100),
    ("<a:svg xmlns:a='urn:a' viewBox='0 0 1 1'></a:svg>", "#000", 0.5, 100),
    ("<svg", "#000", 0.5, 100),
    ('<!DOCTYPE svg [<!ENTITY a "b">]><svg viewBox="0 0 1 1"></svg>', "#000", 0.5, 100),
)

PATHS = (
    "",
    "M0 0L10 10z",
    "m1 2 3 4 5 6 h5 v-5 H0 V0 Z l1 1",
    "M10,10 C20,0 40,0 50,10 S80,20 90,10 s10,10 0,20",
    "M10 80 Q52.5 10 95 80 T180 80 t-20-20",
    "M0 0 S10 10 20 0 M0 0 T 5 5",
    "M0 0 Q1 1 2 0 S 3 3 4 0 C 1 1 2 2 3 3 T 9 9",
    "M80 80 A45 45 0 0 0 125 125 L125 80Z",
    "M230 80 a45 45 30 1 0 45 45",
    "M0 0 A1 1 0 0 1 10 0",
    "M0 0 a0 5 0 0 1 10 0 a5 0 0 0 1 10 0 a5 5 0 0 1 0 0",
    "M0 0 A-20 10 -400 1 1 7 3",
    "M.5.5l-.5-.5 1e1 1E-1+2+3",
    "M 0 0 xyz 1 1",
    "M0 0 a1 1 0 011 1",
    "M0 0 a1 1 0 00 1 1",
    "M0 0 a1 1 1e999 0 0 1 1",
    "M0 0 L1e999 0",
    "M١٠ ५",
    "z",
    "Z M1 1",
    "0 0",
    "M0",
    "M 0 L 1 1",
    "M0 0 C1 2 3 4 5",
    "M0 0 h",
    "M0 0 Z 5 5",
    "M0 0z1",
)

EXTENT_DOCS = (
    _svg('<rect x="0" y="0" width="100" height="100" fill="#000"/><circle cx="50" cy="50" r="30"/>'),
    _svg('<rect x="10" y="20" width="30px" height=" 40 " stroke="red" stroke-width="4"/>'),
    _svg('<g stroke="#000" stroke-width="abc"><line x1="1" y1="2" x2="90" y2="95"/></g>'),
    _svg('<ellipse cx="60" cy="40" rx="5" ry="25"/>', 'viewBox="0 0 100 100" stroke="#000"'),
    _svg('<polygon points="0,0 10,0 10,10 7"/><polyline points="99 99"/>', 'viewBox="10 10 80 80"'),
    _svg('<g transform="scale(2)"><path d="M0 0L999 999"/></g><path transform="" d="M1 1"/>'),
    _svg('<use href="#a"/><image/><text>t</text><switch><circle r="500"/></switch><unknown/>'),
    _svg('<defs><circle r="900"/></defs><mask><circle r="900"/></mask><style>a{}</style><title>x</title>'),
    _svg('<path d="0 0"/><path d="M0"/><path d="M0 0 a1 1 1e999 0 0 1 1"><circle cx="0" r="1"/></path>'),
    _svg('<path d="M0 0 Z 5 5"/>'),
    _svg('<g stroke="none"><path d="M0 0" stroke-width="10"/></g><path stroke="x" d="M0 0"/>'),
    _svg('<circle cx="3" cy="4" r="-100"/>', 'viewBox="0 0 0 0"'),
    _svg("<g/>", 'viewBox="0 0 10"'),
    "<svg/>",
)

TILE_DOCS = (
    _svg('<rect width="100" height="100" fill="#0f766e"/><circle r="5"/>'),
    _svg('<rect width="100" height="100" fill="#0f766e"/>'),
    _svg('<rect width="79.9" height="100" fill="#000"/><g/><circle r="5"/>'),
    _svg('<circle r="40" fill="#abc"/><path d="M0 0"/>'),
    _svg('<ellipse rx="45" ry="40" style="fill: #ABCDEF ; x:y"/><line/>'),
    _svg('<g style="fill:#123456"><polygon points="0 0 90 0 90 90"/></g><text/>'),
    _svg('<g fill="#123456"><path d="M5 5H95V95H5z" style="my-fill: red; fill-rule:evenodd"/></g><use/>'),
    _svg('<path d="M5 5H95V95H5z"/><image/>'),
    _svg('<rect width="100" height="100" style="fill: ; " fill="#111"/><circle r="1"/>'),
    _svg('<rect width="100" height="100" fill="red"/><circle r="1"/>'),
    _svg('<rect width="100" height="100" fill="#1234"/><circle r="1"/>'),
    _svg('<line x2="100" y2="100" fill="#111"/><circle r="1"/>'),
    _svg('<defs><rect/></defs><rect width="100" height="100" fill="#111"/><polyline/>'),
    _svg('<path d="bad 0" fill="#111"/><circle r="1"/>'),
    _svg('<path d="M0" fill="#111"/><circle r="1"/>'),
    _svg('<path d="M0 0 Z 1" fill="#111"/><circle r="1"/>'),
    _svg('<rect width="100" height="100" fill="#111"/><circle r="1"/>', ""),
)


def _masters() -> list[str]:
    """The synthetic sample kit's SVGs, each text once."""
    found = (path.read_text(encoding="utf-8") for base in MASTER_DIRS for path in sorted(base.rglob("*.svg")))
    return list(dict.fromkeys(found))


def _random_paths() -> list[str]:
    """Seeded paths of every command, so that the reach is compared to the bit on many inputs."""
    source = random.Random(1808)  # noqa: S311 (test data)
    counts = {"M": 2, "L": 2, "H": 1, "V": 1, "C": 6, "S": 4, "Q": 4, "T": 2, "A": 7}

    def number() -> str:
        return f"{source.uniform(-200, 200):.{source.randint(0, 6)}f}"

    paths: list[str] = []
    for _ in range(80):
        parts = [f"M{number()} {number()}"]
        for _ in range(source.randint(1, 5)):
            command = source.choice("LHVCSQTAZ")
            if command == "Z":
                parts.append("z")
                continue
            values = [number() for _ in range(counts[command])]
            if command == "A":
                values[3], values[4] = source.choice("01"), source.choice("01")
            parts.append(source.choice((command, command.lower())) + " ".join(values))
        paths.append(" ".join(parts))
    return paths


def _outcome(function: Callable[[], object]) -> dict[str, object]:
    try:
        return {"ok": function()}
    except ParseError:
        return {"error": "xml"}
    except EntitiesForbidden:
        return {"error": "entities"}
    except (ValueError, IndexError) as error:
        return {"error": str(error)}


def _tree(element: Element) -> object:
    return [element.tag, list(element.attrib.items()), [_tree(child) for child in element]]


def _points(data: str) -> list[list[str]]:
    return [[repr(x), repr(y)] for x, y in svgtools.path_points(data)]


def _extent(text: str) -> object:
    extent = svgtools.measure_extent(svgtools.parse(text))
    if extent is None:
        return None
    return {
        "centre": [repr(v) for v in extent.centre],
        "reach": repr(extent.reach),
        "unverified": extent.unverified,
    }


def _text_case(text: str) -> dict[str, object]:
    return {
        "text": text,
        "scan_safety": [[issue.code, issue.message] for issue in svgtools.scan_safety(text)],
        "is_animated": svgtools.is_animated(text),
        "has_reduced_motion_block": svgtools.has_reduced_motion_block(text),
        "used_colours": sorted(svgtools.used_colours(text)),
        "unsupported_colours": sorted(svgtools.unsupported_colours(text)),
        "recolour": svgtools.recolour(text, MAPPING),
        "to_mono": svgtools.to_mono(text),
        "with_dark_style": svgtools.with_dark_style(text, MAPPING),
    }


def _reach_of_disc_and_points() -> list[dict[str, object]]:
    source = random.Random(512)  # noqa: S311 (test data)
    cases: list[dict[str, object]] = []
    for scale in (0.0, 5e-324, 1e-310, 1e-200, 1e-3, 1.0, 1e3, 1e200, 8e307):
        for _ in range(6):
            x, y, cx, cy, radius, pad = (source.uniform(-1, 1) * scale for _ in range(6))
            point = svgtools.Extent(centre=(cx, cy))
            point.point(x, y, pad)
            disc = svgtools.Extent(centre=(cx, cy))
            disc.disc(x, y, radius, pad)
            cases.append(
                {
                    "input": [repr(v) for v in (x, y, cx, cy, radius, pad)],
                    "point": repr(point.reach),
                    "disc": repr(disc.reach),
                }
            )
    return cases


def svg_vectors() -> str:
    masters = _masters()
    document = {
        "safe_tolerance": repr(svgtools.SAFE_TOLERANCE),
        "tile_cover": repr(svgtools.TILE_COVER),
        "colour_props": svgtools.COLOUR_PROPS,
        "mapping": MAPPING,
        "normalise_hex": [[value, svgtools.normalise_hex(value)] for value in HEXES],
        "local": [[tag, svgtools.local(tag)] for tag in LOCAL],
        "texts": [_text_case(text) for text in (*TEXTS, *masters)],
        "parse": [{"text": t, **_outcome(lambda t=t: _tree(svgtools.parse(t)))} for t in PARSE],
        "view_box": [
            [raw, None if box is None else [repr(v) for v in box]]
            for raw in VIEW_BOXES
            for box in (svgtools.view_box(svgtools.parse(_svg("", f'viewBox="{raw}"'))),)
        ],
        "inner_and_box": [
            {"text": t, **_outcome(lambda t=t: list(svgtools.inner_and_box(t)))}
            for t in (*(case[0] for case in COMPOSE), *masters)
        ],
        "compose": [
            {
                "text": text,
                "background": background,
                "scale": repr(scale),
                "size": size,
                **_outcome(
                    lambda t=text, b=background, s=scale, n=size: svgtools.compose_on_background(t, b, s, n)
                ),
            }
            for text, background, scale, size in COMPOSE
        ],
        "path_points": [{"d": d, **_outcome(lambda d=d: _points(d))} for d in PATHS],
        "measure_extent": [
            {"text": t, **_outcome(lambda t=t: _extent(t))}
            for t in (*EXTENT_DOCS, *masters, *(_svg(f'<path d="{d}"/>') for d in _random_paths()))
        ],
        "extent": _reach_of_disc_and_points(),
        "tile_fill": [
            {"text": t, **_outcome(lambda t=t: svgtools.tile_fill(svgtools.parse(t)))}
            for t in (*TILE_DOCS, *masters)
        ],
    }
    return json.dumps(document, indent=1) + "\n"
