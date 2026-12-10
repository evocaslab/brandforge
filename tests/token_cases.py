"""Kits for `tokens.json` and `tokens.css`: what Python writes, as vectors the Rust port must match byte for byte."""

import json
from pathlib import Path
from typing import cast

import yaml

from brandforge.config import parse_brand
from brandforge.tokens import tokens_css, tokens_json

ROOT = Path(__file__).parent.parent
SAMPLE = ROOT / "src" / "brandforge" / "templates" / "init" / "brand.yaml"


def _extended() -> str:
    """The sample with every shape of font and custom token."""
    document = cast("dict[str, object]", yaml.safe_load(SAMPLE.read_text(encoding="utf-8")))
    document["fonts"] = {
        "body": {
            "family": 'Brand "Sans"',
            "fallback": ["ui-sans-serif", "2nd-Font", "Noto-Sans", "Segoe UI", "Sans-Serif"],
            "license": "OFL-1.1",
            "license_file": "legal/OFL-Inter.txt",
            "files": [
                {"path": "fonts\\a.woff2", "weight": "100 900", "style": "italic"},
                {"path": "fonts/b.woff2", "unicode_range": "U+0000-00FF, U+4??"},
            ],
        },
        "mono": {"family": "monospace", "fallback": ["Courier"]},
    }
    document["tokens"] = {
        "space": {"1": "4px", "2xl": "-2.25rem", "half": "2.50px", "round": "3.0rem"},
        "motion": {"fast": "150ms", "slow": "1.5s", "bad": "1.s", "calc": "calc(1px + 2px)"},
        "number": {"whole": 3, "float": 1.0, "part": 0.125, "zero": 0},
        "words": {"only": "ease-in"},
    }
    return yaml.safe_dump(document, sort_keys=False, allow_unicode=True)


def token_vectors() -> str:
    kits = {"sample": SAMPLE.read_text(encoding="utf-8"), "extended": _extended()}
    cases = {}
    for name, text in kits.items():
        brand = parse_brand(text)
        cases[name] = {"brand_yaml": text, "json": tokens_json(brand), "css": tokens_css(brand)}
    return json.dumps({"cases": cases}, indent=1, ensure_ascii=False) + "\n"
