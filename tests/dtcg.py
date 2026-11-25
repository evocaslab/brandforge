"""A small validator for the parts of the W3C DTCG 2025.10 format that brandforge writes.

Covers color, dimension, duration, number and fontFamily. It returns the problems found; an empty list means valid.
"""

# pyright: reportUnknownMemberType=false, reportUnknownVariableType=false, reportUnknownArgumentType=false
# (The input is parsed JSON: its nodes are checked at run time, so their types are unknown here.)

import re
from collections.abc import Callable, Mapping

_HEX = re.compile(r"^#[0-9A-Fa-f]{6}$")
_NAME_BAD = re.compile(r"[{}.]")
_COLOUR_SPACES = frozenset(
    {"srgb", "srgb-linear", "hsl", "hwb", "lab", "lch", "oklab", "oklch", "display-p3", "a98-rgb"},
)
_UNITS = {"dimension": {"px", "rem"}, "duration": {"ms", "s"}}


def _is_number(value: object) -> bool:
    return isinstance(value, int | float) and not isinstance(value, bool)


def _color(value: object, where: str) -> list[str]:
    if not isinstance(value, dict):
        return [f"{where}: a color $value must be an object, got {value!r}"]
    problems: list[str] = []
    if value.get("colorSpace") not in _COLOUR_SPACES:
        problems.append(f"{where}: unknown colorSpace {value.get('colorSpace')!r}")
    components = value.get("components")
    if not isinstance(components, list) or len(components) != 3:
        problems.append(f"{where}: components must be a list of 3")
    elif not all(_is_number(c) and 0 <= c <= 1 for c in components):
        problems.append(f"{where}: srgb components must be numbers in 0..1")
    if "hex" in value and not (isinstance(value["hex"], str) and _HEX.match(value["hex"])):
        problems.append(f"{where}: hex must be #RRGGBB")
    if "alpha" in value and not (_is_number(value["alpha"]) and 0 <= value["alpha"] <= 1):
        problems.append(f"{where}: alpha must be 0..1")
    return problems


def _unit_value(kind: str) -> Callable[[object, str], list[str]]:
    def check(value: object, where: str) -> list[str]:
        if isinstance(value, dict) and _is_number(value.get("value")) and value.get("unit") in _UNITS[kind]:
            return []
        return [f"{where}: a {kind} $value needs a number `value` and a `unit` in {sorted(_UNITS[kind])}"]

    return check


def _number(value: object, where: str) -> list[str]:
    return [] if _is_number(value) else [f"{where}: a number $value must be a number, got {value!r}"]


def _font_family(value: object, where: str) -> list[str]:
    names = value if isinstance(value, list) else [value]
    if names and all(isinstance(name, str) and name for name in names):
        return []
    return [f"{where}: a fontFamily $value must be a string or a non-empty list of strings"]


_CHECKS: dict[str, Callable[[object, str], list[str]]] = {
    "color": _color,
    "dimension": _unit_value("dimension"),
    "duration": _unit_value("duration"),
    "number": _number,
    "fontFamily": _font_family,
}


def _token(child: Mapping[str, object], own: object, where: str) -> list[str]:
    token_type = child.get("$type", own)
    if not isinstance(token_type, str):
        problems = [f"{where}: the token has no $type (own or inherited)"]
    elif token_type not in _CHECKS:
        problems = [f"{where}: unsupported $type {token_type!r}"]
    else:
        problems = _CHECKS[token_type](child["$value"], where)
    extra = [key for key in child if not key.startswith("$")]
    if extra:
        problems.append(f"{where}: a token must not hold members {extra}")
    return problems


def _walk(node: Mapping[str, object], inherited: object, path: str) -> list[str]:
    problems: list[str] = []
    own = node.get("$type", inherited)
    for key, child in node.items():
        where = f"{path}.{key}" if path else key
        if key.startswith("$"):
            if key == "$extensions" and not isinstance(child, dict):
                problems.append(f"{where}: must be an object")
            continue
        if _NAME_BAD.search(key):
            problems.append(f"{where}: names must not contain '{{', '}}' or '.'")
        if not isinstance(child, dict):
            problems.append(f"{where}: a group member must be a token or a group (an object), got {child!r}")
        elif "$value" in child:
            problems.extend(_token(child, own, where))
        else:
            problems.extend(_walk(child, own, where))
    return problems


def validate(document: object) -> list[str]:
    if not isinstance(document, dict):
        return ["the document root must be an object"]
    return _walk(document, None, "")
