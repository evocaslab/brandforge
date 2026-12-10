"""Vectors for the exporters, the terminal palette and the REUSE snippet, and for the YAML they are written with."""

import json
import random
from dataclasses import asdict
from typing import cast

import yaml

from brandforge.config import parse_brand
from brandforge.exporters import brand_yml, design_md, vale
from brandforge.legal import reuse_snippet
from brandforge.terminal import palette_json, terminal_rows
from tests.token_cases import SAMPLE

# Words a YAML or Vale writer can get wrong.
NASTY = (
    "yes",
    "No",
    "null",
    "~",
    "1_000",
    "0x1F",
    "1:30",
    "1.5",
    ".5",
    "-3",
    "2026-01-02",
    "<<",
    "=",
    "- item",
    "? what",
    "a: b",
    "a #b",
    "a#b",
    "key:",
    "[x]",
    "{x}",
    "*star*",
    "&amp",
    "it's",
    '"quoted"',
    "back\\slash",
    "a.b (c|d)+",
    "---",
    "...",
    "100%",
    "@home",
    "tab\there",
    "Straße",
    "STRASSEN",
    "Σίσυφος",
    "ґава",
    "emoji \U0001f600",
    "nbsp x",
    "bell\u0007x",
)
LONG = "a long phrase " * 100 + "end"
LONG_ONE_WORD = "x" * 130


def _extended() -> str:
    """The sample with every branch of the exporters: voice, tokens, fonts, licences, dark variants, long texts."""
    document = cast("dict[str, object]", yaml.safe_load(SAMPLE.read_text(encoding="utf-8")))
    languages = cast("list[dict[str, str]]", document["languages"])
    codes = [language["code"] for language in languages]
    document["tagline"] = dict.fromkeys(codes, "Fast: yes # really, " + LONG)
    roles = cast("dict[str, dict[str, object]]", document["roles"])
    roles["link"] = {"light": "#0F766E", "dark": "#0F766E"}
    roles["primary-text"] = {"light": "#777777", "dark": "#767676", "meaning": dict.fromkeys(codes, "Links")}
    roles["error"] = {"light": "#ff0000", "dark": "#00ff00"}
    pairs = cast("list[dict[str, object]]", document.setdefault("pairs", []))
    pairs.extend(
        [
            {"fg": "link", "bg": "link", "kind": "ui", "level": "aaa"},
            {"fg": "error", "bg": "link", "themes": ["dark"], "kind": "large-text", "use": "Alerts"},
            {"fg": "error", "bg": "link", "themes": ["light"]},
            {"fg": "error", "bg": "link"},
        ],
    )
    document["fonts"] = {
        "body": {
            "family": "Example Sans",
            "fallback": ["sans-serif"],
            "license": "OFL-1.1",
            "files": [
                {"path": "fonts/a.woff2", "weight": "100 900", "style": "italic"},
                {"path": "fonts/b.woff2", "weight": "700"},
                {"path": "fonts/c.woff2", "weight": 450},
            ],
        },
        "display": {
            "family": "Example Sans",
            "fallback": ["serif"],
            "files": [{"path": "fonts/b.woff2", "weight": "700"}],
        },
        "mono": {"family": "monospace", "fallback": ["Courier"]},
    }
    document["tokens"] = {
        "radius": {"s": "4px", "m": "0.5em", "calc": "calc(1px + 2px)", "n": 3},
        "space": {"1": "4px", "2": 8, "3": 1.5, "4": 1e-07, "5": 1e17, "6": "-2.25rem", "word": "wide"},
        "duration": {
            "fast": "150ms",
            "slow": "1.5s",
            "tiny": "0.0000001s",
            "part": "0.1234567s",
            "word": "ease",
        },
    }
    words = [{"word": word, "use": word[::-1].strip() or "x"} for word in NASTY[::2]]
    words += [{"word": word} for word in NASTY[1::2]]
    words += [{"word": LONG_ONE_WORD, "use": LONG}, {"word": "Utilise", "use": "use"}]
    document["voice"] = {
        "personality": [{"is": dict.fromkeys(codes, "plain"), "not": dict.fromkeys(codes, "blunt")}],
        "do_dont": [{"do": dict.fromkeys(codes, "Say it"), "dont": dict.fromkeys(codes, "Hint")}],
        "banned": {codes[0]: words, codes[-1]: [{"word": "utilise"}, {"word": "leverage"}]},
        "spellings": ["ExampleCo", "Example.Co", "abc"],
    }
    document["legal"] = {
        "owner": 'Example "Co" \\ Ltd',
        "artwork_license": "CC-BY-4.0",
        "assets": {
            cast("list[dict[str, str]]", document["assets"])[0]["id"]: {"artwork_license": "LicenseRef-Own"}
        },
    }
    document["exports"] = ["brand-yml", "vale", "design-md"]
    return yaml.safe_dump(document, sort_keys=False, allow_unicode=True)


def _bare() -> str:
    """A kit with nothing optional: sections are left out, and the voice block has one kind of word."""
    return """\
schema: 1
name: {en: Example Co}
tagline: {en: Things}
mission: {en: Do things}
vision: {en: See things}
languages: [{code: en, label: EN}]
default_language: en
roles:
  success: {light: "#000000", dark: "#000000"}
assets: [{id: art, form: still, path: art.svg, dark: false, mono: false}]
voice: {banned: {en: [{word: synergy}]}}
icons: {background_role: success}
"""


def export_vectors() -> str:
    kits = {"sample": SAMPLE.read_text(encoding="utf-8"), "extended": _extended(), "bare": _bare()}
    cases = {}
    for name, text in kits.items():
        brand = parse_brand(text)
        files = brand_yml.render(brand) | vale.render(brand) | design_md.render(brand)
        cases[name] = {
            "brand_yaml": text,
            "files": files,
            "terminal": palette_json(brand),
            "terminal_rows": [asdict(row) for row in terminal_rows(brand)],
            "reuse": reuse_snippet(brand),
        }
    return json.dumps({"cases": cases}, indent=1, ensure_ascii=False) + "\n"


# Pieces of the random strings: indicators, spaces, breaks, controls and letters.
_PIECES = (
    *"abAZ01_ .:-?,[]{}#&*!|>'\"%@`=~<+\\/",
    "  ",
    ": ",
    " #",
    "\n",
    "\r",
    "\t",
    "\x00",
    "\x1b",
    "\x7f",
    "\x85",
    "\xa0",
    " ",
    "﻿",
    "é",
    "я",
    "\U0001f600",
    "yes",
    "null",
    "---",
    "...",
)


def _text(rng: random.Random) -> str:
    return "".join(rng.choice(_PIECES) for _ in range(rng.randint(0, 9)))


def _long(rng: random.Random) -> str:
    """Longer than the 1000-column width, so that it folds."""
    words = ["word", " ", " ", "  ", "'", "я", "\t", "\n", ": ", "x" * 40]
    chosen = words[: rng.choice((5, 7, 10))]
    return "".join(rng.choice(chosen) for _ in range(600))


def _value(rng: random.Random, depth: int) -> object:
    kind = rng.randint(0, 9 if depth < 3 else 6)
    if kind == 7:
        return [_value(rng, depth + 1) for _ in range(rng.randint(0, 3))]
    if kind >= 8:
        return {_text(rng): _value(rng, depth + 1) for _ in range(rng.randint(0, 3))}
    scalars: tuple[object, ...] = (
        rng.randint(-1000, 1000),
        rng.choice((True, False, None)),
        rng.choice((1.5, 1e-07, 1e17, -0.0)),
    )
    return scalars[kind] if kind < len(scalars) else _text(rng)


def yaml_vectors() -> str:
    rng = random.Random(20261210)  # noqa: S311
    values: list[object] = [{word: word} for word in NASTY]
    values += [{"k" * size: [{"k" * size: {}}]} for size in (122, 123)]
    values += [{_text(rng): _value(rng, 0) for _ in range(3)} for _ in range(300)]
    values += [{"long": [_long(rng)], _long(rng)[:100]: _long(rng)} for _ in range(12)]
    cases = [
        [value, yaml.safe_dump(value, sort_keys=False, allow_unicode=True, width=1000)] for value in values
    ]
    return json.dumps(cases, ensure_ascii=False, separators=(",", ":")) + "\n"
