"""Kits the Python and the Rust loader must read the same way (see `parity_vectors.py`). All names are synthetic."""

import json
import tempfile
from pathlib import Path

from brandforge.config import ConfigError, load_brand

# An error line with one of these words comes from a library (JSON Schema, YAML), whose wording differs: the Rust
# loader only has to refuse the same kit.
FOREIGN = ("not valid YAML",)

HEAD = """\
schema: 1
name: {en: Example Co}
tagline: {en: Things}
mission: {en: Do things}
vision: {en: See things}
languages: [{code: en, label: EN}]
default_language: en
"""
ROLES = """\
roles:
  paper: {light: "#FFFFFF", dark: "#000000"}
  ink: {light: "#000000", dark: "#FFFFFF"}
"""
ASSETS = "assets: [{id: mark, form: mark, path: mark.svg}]\n"
BASE = HEAD + ROLES + ASSETS

FULL = (
    BASE
    + """\
profile: cli
pairs: [{fg: ink, bg: paper, use: body}]
fonts:
  body: {family: Example Sans, fallback: [sans-serif], files: [{path: fonts/a.woff2, weight: "100 900"}]}
tokens: {space: {"2": 8px, "1": 4px}, line: {tight: 1.2, one: 1}}
voice:
  personality: [{is: {en: plain}, not: {en: blunt}}]
  banned: {en: [{word: utilise, use: use}]}
  spellings: [ExampleCo]
legal: {owner: Example Co, artwork_license: CC-BY-4.0, assets: {mark: {artwork_license: MIT}}}
exports: [vale, dtcg]
book:
  usage:
    clear_space: {fraction: 0.5}
    rules: [{kind: dont, text: {en: Never}, treatment: stretch, on: ink}]
development:
  items:
    - id: motto
      title: {en: Motto}
      kind: copy
      status: exploring
      variants: [{id: a, label: A, author: Ann, date: "2026-01-02", text: Hello}]
      comments: [{id: c1, author: Ann, date: "2026-01-03", text: Fine}]
"""
)

# Every cross-field rule at once.
INCONSISTENT = (
    HEAD.replace("default_language: en", "default_language: fr").replace("{en: Things}", "{de: Dinge}")
    + ROLES
    + """\
assets:
  - {id: mark, form: mark, path: mark.svg, colour_map: {nope: ink}}
  - {id: still, form: still, path: still.svg}
  - {id: still, form: still, path: still.svg}
pairs: [{fg: ghost, bg: paper}]
icons: {background_role: ghost}
cvd: {groups: [[ink, ghost]]}
tokens: {color: {a: 1}}
exports: [vale]
voice:
  banned: {de: [{word: Utilise}, {word: utilise}]}
  spellings: [A, A]
legal: {owner: Example Co, artwork_license: MIT, assets: {gone: {artwork_license: MIT}}}
book:
  usage: {min_sizes: [{asset: gone, px: 8}], rules: [{kind: do, text: {de: x}, background: ghost}]}
  sections: [{id: a, title: {en: A}, files: {de: a.md}}, {id: a, title: {en: A}, files: {en: a.md}}]
development:
  items:
    - id: one
      title: {en: One}
      kind: mark
      status: chosen
      pick: ghost
      comments: [{author: Ann, date: "2026-01-03", text: {de: x}, reply_to: gone}]
    - {id: one, title: {en: One}, kind: mark, status: idea, became: gone}
"""
)

# Rules of single parts: reported alone, before the cross-field rules.
BAD_PARTS = (
    HEAD.replace("default_language: en", "default_language: fr")
    + ROLES
    + """\
fonts: {body: {family: Example Sans, fallback: [serif], files: [{path: ../a.woff2}]}}
assets:
  - id: mark
    form: mark
    path: mark.svg
    animation:
      duration: 2
      parts: [{target: "#a", preset: fade, count: 2, speed: 1}, {target: "#b", preset: spin}]
  - id: still
    form: still
    path: still.svg
    animation: {duration: 2, parts: [{target: "#a", preset: fade, start: 1.5, duration: 1}]}
development:
  items:
    - id: one
      title: {en: One}
      kind: mark
      status: idea
      variants:
        - {id: a, label: A, author: Ann, date: "2026-01-02"}
        - {id: b, label: B, author: Ann, date: "2026-01-02", text: x, path: x.svg}
        - {id: c, label: C, author: Ann, date: "2026-01-02", colours: {}}
"""
)


def _animated(*animations: str) -> str:
    """The base kit with one animated asset per flow mapping."""
    assets = "".join(
        f"  - {{id: a{number}, form: mark, path: a.svg, animation: {animation}}}\n"
        for number, animation in enumerate(animations)
    )
    return HEAD + ROLES + "assets:\n" + assets


# Timeline presets that load.
TIMELINE = _animated(
    '{duration: 4, loop: true, parts: [{target: "#a", preset: fade, duration: 1, back: true}, '
    '{target: "#a", preset: fade-out, start: 2, opacity: 0.2}, '
    '{target: "#a", preset: slide, to_offset: [4, 0]}, '
    '{target: "#b", preset: colour, from_colour: "#112233"}]}',
    '{duration: 2, still: end, parts: [{target: "#a", preset: fade}]}',
    '{duration: 2, still: 1.5, parts: [{target: "#a", preset: fade}]}',
)

# Each timeline rule refused once; a looping spin also overlaps nothing, and the first rule wins.
BAD_TIMELINE = _animated(
    '{duration: 2, loop: true, replay: [hover], parts: [{target: "#a", preset: spin, speed: 1}]}',
    '{duration: 2, loop: true, parts: [{target: "#a", preset: draw-in}]}',
    '{duration: 2, parts: [{target: "#a", preset: slide, to_offset: [1, 1]}, '
    '{target: "#a", preset: slide, start: 1, to_offset: [2, 2]}]}',
    '{duration: 2, parts: [{target: "#a", preset: fade, back: false}, '
    '{target: "#a", preset: fade-out, start: 3}]}',
    '{duration: 2, still: 2.5, parts: [{target: "#a", preset: fade, start: 3}]}',
)

BAD_TIMELINE_PARTS = _animated(
    '{duration: 2, parts: [{target: "#a", preset: slide}, {target: "#a", preset: colour}, '
    '{target: "#a", preset: draw-in, back: true, opacity: 0.5, to_offset: [1, 1]}, '
    '{target: "#a", preset: fade, from_colour: "#112233", to_colour: "#112233"}]}'
)

GROUPED = """\
schema: 2
languages: [{code: en, label: EN}]
default_language: en
identity: {name: {en: Example Co}, tagline: {en: Things}, mission: {en: Do}, vision: {en: See}}
tokens:
  palette: {white: "#FFFFFF", black: "#000000"}
  colour:
    paper: {light: "{palette.white}", dark: "{palette.black}"}
    ink: {light: "{palette.black}", dark: "{palette.white}"}
  type: {families: {body: {family: Example Sans, fallback: [sans-serif]}}, required_chars: abc}
  custom: {radius: {sm: 2px}}
assets: [{id: mark, form: mark, path: mark.svg}]
outputs: {app_icons: {background_role: ink}, exports: [dtcg]}
checks: {pairs: [{fg: ink, bg: paper}], budgets: {svg_bytes: 100}}
"""

FAMILY = BASE + 'fonts: {body: {family: Example Sans, fallback: [serif], files: [{path: "f.woff2"}]}}\n'
CHILD = """\
schema: 1
extends: ../../family/brand.yaml
name: {en: Example App}
roles: {ink: {light: "#111111"}}
"""

# name -> files below the repository root; the kit read is always `app/brand/brand.yaml`.
KIT = "app/brand/brand.yaml"
PARENT = "family/brand.yaml"

CASES: dict[str, dict[str, str]] = {
    "minimal": {KIT: BASE},
    "full": {KIT: FULL},
    "inconsistent": {KIT: INCONSISTENT},
    "bad-parts": {KIT: BAD_PARTS},
    "timeline": {KIT: TIMELINE},
    "bad-timeline": {KIT: BAD_TIMELINE},
    "bad-timeline-parts": {KIT: BAD_TIMELINE_PARTS},
    "grouped": {KIT: GROUPED},
    "grouped-unknown-palette": {KIT: GROUPED.replace('"{palette.black}", dark', '"{palette.gone}", dark')},
    "grouped-inconsistent": {
        KIT: GROUPED.replace("background_role: ink", "background_role: ghost")
        .replace("{fg: ink", "{fg: ghost")
        .replace("tagline: {en: Things}", "tagline: {de: Dinge}"),
    },
    "grouped-bad-font-path": {
        KIT: GROUPED.replace("fallback: [sans-serif]", "fallback: [serif], files: [{path: /a.woff2}]"),
    },
    "extends": {KIT: CHILD, PARENT: FAMILY},
    "extends-null-unsets": {KIT: CHILD + "fonts: null\n", PARENT: FAMILY},
    "extends-cycle": {KIT: CHILD, PARENT: BASE + "extends: ../app/brand/brand.yaml\n"},
    "extends-missing": {KIT: CHILD},
    "extends-absolute": {KIT: BASE + "extends: /etc/brand.yaml\n"},
    "extends-url": {KIT: BASE + "extends: https://example.org/brand.yaml\n"},
    "extends-outside": {KIT: BASE + "extends: ../../../brand.yaml\n"},
    "extends-blank": {KIT: BASE + 'extends: " "\n'},
    "extends-schema-mismatch": {KIT: CHILD, PARENT: GROUPED},
    "extends-family-not-a-mapping": {KIT: CHILD, PARENT: "- a\n"},
    "not-a-mapping": {KIT: "- a\n"},
    "not-yaml": {KIT: "a: [\n"},
    "unknown-key": {KIT: BASE + "surprise: 1\n"},
    "bad-colour": {KIT: BASE.replace("#FFFFFF", "white", 1)},
    "missing-property": {KIT: BASE.replace(ASSETS, "")},
    "wrong-type": {KIT: BASE.replace(ASSETS, "assets: 3\n")},
    "wrong-nested-type": {KIT: BASE.replace("path: mark.svg", "path: 3")},
    "extra-nested-key": {KIT: BASE.replace("path: mark.svg}", "path: mark.svg, surprise: 1}")},
    "bad-enum": {KIT: BASE + "profile: nope\n"},
    "bad-optional": {KIT: BASE + "legal: 3\n"},
    "bad-optional-nested": {KIT: BASE + "legal: {owner: 3}\n"},
    "bad-list-items": {KIT: BASE + "pairs: [{fg: ink}, 7]\nexports: [1, vale]\n"},
    "bad-bool-and-float": {
        KIT: BASE + "tokens: {line: {a: [1, 2.5]}}\nbook: {usage: {clear_space: {fraction: 0}}}\n",
    },
    "grouped-missing-property": {
        KIT: GROUPED.replace("assets: [{id: mark, form: mark, path: mark.svg}]\n", "")
    },
}


def _outcome(files: dict[str, str]) -> dict[str, object]:
    with tempfile.TemporaryDirectory() as temporary:
        root = Path(temporary).resolve() / "repo"
        for name, text in {".git/HEAD": "", **files}.items():
            path = root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            _ = path.write_text(text, encoding="utf-8")
        try:
            brand = load_brand(root / Path(KIT).parent)
        except ConfigError as error:
            return {"errors": [line.replace(str(root), "<root>") for line in error.problems]}
        return {"brand": brand.model_dump(by_alias=True, mode="json")}


def loader_vectors() -> str:
    document = {
        "foreign": FOREIGN,
        "cases": [{"name": name, "files": files, **_outcome(files)} for name, files in CASES.items()],
    }
    return json.dumps(document, indent=1) + "\n"
