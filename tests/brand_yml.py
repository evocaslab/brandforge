"""Validate a brand.yml document against the vendored schema (`tests/fixtures/brand-yml/`, see its SOURCE.md).

The published `brand.schema.json` is filtered from Quarto's schemas and keeps Quarto's own `object` keyword, which a
JSON Schema validator ignores: as published it accepts almost any document. So the document is checked twice:

1. against the published schema as is (Draft 2020-12), and
2. against a standard copy: every `{"object": {"properties": P}}` becomes `{"type": "object", "properties": P}`, and a
   top-level definition that `brand.schema.yml` marks `closed: true` (and that has no `super`, whose properties the
   JSON export drops) gets `additionalProperties: false` and its `required` list.

Then two rules the schema cannot say: a logo size names an entry of `logo.images`, and a theme colour that is not a
hex value names a palette entry. It returns the problems found; an empty list means valid.
"""

# pyright: reportUnknownMemberType=false, reportUnknownVariableType=false, reportUnknownArgumentType=false
# (The input and the schemas are parsed JSON/YAML: their nodes are checked at run time, so their types are unknown.)

import copy
import json
import re
from functools import cache
from pathlib import Path

import yaml
from jsonschema import Draft202012Validator

FIXTURES = Path(__file__).parent / "fixtures" / "brand-yml"
_HEX = re.compile(r"^#[0-9A-Fa-f]{6}$")
_THEME = (
    "foreground",
    "background",
    "primary",
    "secondary",
    "tertiary",
    "success",
    "info",
    "warning",
    "danger",
    "light",
    "dark",
    "link",
)


def _pascal(schema_id: str) -> str:
    return "".join(part.capitalize() for part in schema_id.split("-"))


def _standard(node: object) -> object:
    if isinstance(node, list):
        return [_standard(item) for item in node]
    if not isinstance(node, dict):
        return node
    out = {key: _standard(value) for key, value in node.items() if key != "object"}
    if "object" in node:
        out["type"] = "object"
        properties = node["object"].get("properties") or {}
        if properties:
            out["properties"] = _standard(properties)
    return out


@cache
def published() -> dict[str, object]:
    return json.loads((FIXTURES / "brand.schema.json").read_text(encoding="utf-8"))


@cache
def strict() -> dict[str, object]:
    schema = _standard(copy.deepcopy(published()))
    assert isinstance(schema, dict)
    quarto = yaml.safe_load((FIXTURES / "brand.schema.yml").read_text(encoding="utf-8"))
    for item in quarto:
        shape = item.get("object")
        definition = schema["$defs"].get(_pascal(item["id"]))
        if not isinstance(shape, dict) or definition is None or "super" in shape:
            continue
        if shape.get("closed") is True:
            definition["additionalProperties"] = False
        if shape.get("required"):
            definition["required"] = list(shape["required"])
    return schema


def _schema_problems(schema: dict[str, object], document: object, label: str) -> list[str]:
    Draft202012Validator.check_schema(schema)
    found = Draft202012Validator(schema).iter_errors(document)  # pyright: ignore[reportArgumentType]  # parsed YAML
    errors = sorted(found, key=lambda e: list(e.absolute_path))
    return [f"{label}: {'.'.join(map(str, e.absolute_path)) or '(root)'}: {e.message}" for e in errors]


def _reference_problems(document: dict[str, object]) -> list[str]:
    problems: list[str] = []
    logo = document.get("logo")
    if isinstance(logo, dict):
        images = logo.get("images") or {}
        for size in ("small", "medium", "large"):
            value = logo.get(size)
            names = list(value.values()) if isinstance(value, dict) else [value] if value is not None else []
            problems.extend(
                f"logo.{size}: {name!r} is not in logo.images" for name in names if name not in images
            )
    color = document.get("color")
    if isinstance(color, dict):
        palette = color.get("palette") or {}
        problems.extend(
            f"color.palette.{name}: {value!r} is not #RRGGBB"
            for name, value in palette.items()
            if not (isinstance(value, str) and _HEX.match(value))
        )
        for key in _THEME:
            value = color.get(key)
            if isinstance(value, str) and not _HEX.match(value) and value not in palette:
                problems.append(f"color.{key}: {value!r} is neither #RRGGBB nor a palette name")
    return problems


def validate(document: object) -> list[str]:
    if not isinstance(document, dict):
        return ["the document root must be a mapping"]
    return [
        *_schema_problems(published(), document, "published schema"),
        *_schema_problems(strict(), document, "strict schema"),
        *_reference_problems(document),
    ]
