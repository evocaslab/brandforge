"""Validate a DESIGN.md file against the Google Labs spec, version `alpha` (docs/spec.md of google-labs-code/design.md).

Checks the shape the spec states: front matter between `---` lines that parses as a YAML mapping; `version` "alpha"
and `name` a string; `colors` maps names to CSS colours (here: `#RRGGBB`) or to one level of groups; a `light` group
and a `dark` group hold the same names, and no name is both flat and grouped (the linter rejects such a collision);
`typography` tokens use only the spec's properties, `fontWeight` a number, `fontSize`/`letterSpacing` dimensions;
`rounded`/`spacing` are dimensions (spacing also numbers); `motion` tokens have `duration`/`delay` in ms; every
`{path}` reference in `components` resolves to a defined token (a primitive leaf such as `colors.light.primary`, or a
whole typography/motion token, which the spec allows inside components). The body
has no duplicate `##` heading, and the known sections come in the spec's order. Returns the problems; empty = valid.
"""

import re
from typing import cast

import yaml

VERSION = "alpha"
SECTION_ORDER = (
    "Overview",
    "Colors",
    "Typography",
    "Layout",
    "Elevation & Depth",
    "Shapes",
    "Motion & Micro-interaction",
    "Voice & Content Strategy",
    "Components",
    "Do's and Don'ts",
)
ALIASES = {
    "Brand & Style": "Overview",
    "Layout & Spacing": "Layout",
    "Elevation": "Elevation & Depth",
    "Motion & Micro-interactions": "Motion & Micro-interaction",
    "Motion": "Motion & Micro-interaction",
}
TYPOGRAPHY_KEYS = frozenset(
    {"fontFamily", "fontSize", "fontWeight", "lineHeight", "letterSpacing", "fontFeature", "fontVariation"}
)
MOTION_KEYS = frozenset({"duration", "delay", "timingFunction"})
_HEX = re.compile(r"^#[0-9A-F]{6}$")
_DIMENSION = re.compile(r"^-?\d+(?:\.\d+)?(?:px|em|rem)$")
_DURATION = re.compile(r"^\d+(?:\.\d+)?ms$")
_REF = re.compile(r"^\{([A-Za-z0-9_-]+(?:\.[A-Za-z0-9_-]+)+)\}$")
_FRONT = re.compile(r"\A---\n(.*?\n)---\n", re.DOTALL)


def split(text: str) -> tuple[dict[str, object], str]:
    """The front matter as a mapping and the Markdown body; raises ValueError when there is no front matter."""
    match = _FRONT.match(text)
    if match is None:
        msg = "no YAML front matter at the start"
        raise ValueError(msg)
    raw: object = yaml.safe_load(match[1])
    if not isinstance(raw, dict):
        msg = "front matter is not a YAML mapping"
        raise ValueError(msg)  # noqa: TRY004 (a parse problem, reported as one message)
    return cast("dict[str, object]", raw), text[match.end() :]


def _mapping(value: object) -> dict[str, object] | None:
    return cast("dict[str, object]", value) if isinstance(value, dict) else None


def color_groups(value: object) -> tuple[dict[str, str], dict[str, dict[str, str]]]:
    """Flat colours and the groups (name -> colours); a value of another type is left out (`_colors` reports it)."""
    colors = _mapping(value) or {}
    flat = {key: item for key, item in colors.items() if isinstance(item, str)}
    groups: dict[str, dict[str, str]] = {}
    for key, item in colors.items():
        group = _mapping(item)
        if group is not None:
            groups[key] = {name: v for name, v in group.items() if isinstance(v, str)}
    return flat, groups


def _colors(colors: object) -> list[str]:
    tree = _mapping(colors)
    if tree is None:
        return ["colors: not a mapping"]
    problems: list[str] = []
    for key, value in tree.items():
        group = _mapping(value)
        values = group.items() if group is not None else [(key, value)]
        for name, item in values:
            where = f"colors.{key}.{name}" if group is not None else f"colors.{key}"
            if not isinstance(item, str) or not _HEX.match(item):
                problems.append(f"{where}: {item!r} is not #RRGGBB")
    flat, groups = color_groups(tree)
    light, dark = groups.get("light"), groups.get("dark")
    if (light is None) != (dark is None) or (
        light is not None and dark is not None and set(light) != set(dark)
    ):
        problems.append("colors: the light and dark groups must hold the same names")
    problems.extend(
        f"colors.{name}: both flat and in group {group}"
        for group, names in groups.items()
        for name in names
        if name in flat
    )
    return problems


def _typography(typography: object) -> list[str]:
    tree = _mapping(typography)
    if tree is None:
        return ["typography: not a mapping"]
    problems: list[str] = []
    for name, value in tree.items():
        token = _mapping(value)
        if token is None or not token:
            problems.append(f"typography.{name}: not a token object")
            continue
        problems.extend(
            f"typography.{name}.{key}: not a spec property" for key in token if key not in TYPOGRAPHY_KEYS
        )
        if "fontFamily" in token and not isinstance(token["fontFamily"], str):
            problems.append(f"typography.{name}.fontFamily: not a string")
        if "fontWeight" in token and not isinstance(token["fontWeight"], int):
            problems.append(f"typography.{name}.fontWeight: not a number")
        problems.extend(
            f"typography.{name}.{key}: not a dimension"
            for key in ("fontSize", "letterSpacing")
            if key in token and not (isinstance(token[key], str) and _DIMENSION.match(str(token[key])))
        )
    return problems


def _scale(key: str, value: object, *, numbers: bool) -> list[str]:
    tree = _mapping(value)
    if tree is None:
        return [f"{key}: not a mapping"]
    return [
        f"{key}.{name}: {item!r} is not a dimension"
        for name, item in tree.items()
        if not (isinstance(item, str) and _DIMENSION.match(item))
        and not (numbers and isinstance(item, int | float) and not isinstance(item, bool))
    ]


def _motion(value: object) -> list[str]:
    tree = _mapping(value)
    if tree is None:
        return ["motion: not a mapping"]
    problems: list[str] = []
    for name, item in tree.items():
        token = _mapping(item)
        if token is None or not token:
            problems.append(f"motion.{name}: not a token object")
            continue
        problems.extend(
            f"motion.{name}.{key}: not a spec property" for key in token if key not in MOTION_KEYS
        )
        problems.extend(
            f"motion.{name}.{key}: not a duration in ms"
            for key in ("duration", "delay")
            if key in token and not (isinstance(token[key], str) and _DURATION.match(str(token[key])))
        )
    return problems


def _leaves(tree: dict[str, object], prefix: str) -> set[str]:
    """Dot paths of the tree's leaves, as the linter's symbol table flattens groups (`colors.light.primary`)."""
    out: set[str] = set()
    for key, value in tree.items():
        group = _mapping(value)
        if group is None:
            out.add(f"{prefix}.{key}")
        else:
            out |= _leaves(group, f"{prefix}.{key}")
    return out


def _token_paths(tree: dict[str, object]) -> set[str]:
    """Every path a component may reference: primitive leaves, plus whole typography/motion tokens (composites)."""
    paths: set[str] = set()
    for category in ("colors", "rounded", "spacing"):
        group = _mapping(tree.get(category))
        if group is not None:
            paths |= _leaves(group, category)
    for category in ("typography", "motion"):
        group = _mapping(tree.get(category))
        if group is not None:
            paths |= {f"{category}.{name}" for name in group}
    return paths


def _components(tree: dict[str, object]) -> list[str]:
    components = _mapping(tree["components"])
    if components is None:
        return ["components: not a mapping"]
    paths = _token_paths(tree)
    problems: list[str] = []
    for name, value in components.items():
        props = _mapping(value)
        if props is None or not props:
            problems.append(f"components.{name}: not a token object")
            continue
        for key, item in props.items():
            if not isinstance(item, str):
                continue
            match = _REF.match(item)
            if item.startswith("{") and match is None:
                problems.append(f"components.{name}.{key}: {item!r} is not a {{path}} reference")
            elif match is not None and match[1] not in paths:
                problems.append(f"components.{name}.{key}: {item!r} does not resolve to a token")
    return problems


def headings(body: str) -> list[str]:
    return [line[3:].strip() for line in body.splitlines() if line.startswith("## ")]


def _body(body: str) -> list[str]:
    found = headings(body)
    problems = [f"body: heading {h!r} repeated" for h in sorted(set(found)) if found.count(h) > 1]
    known = [ALIASES.get(h, h) for h in found if ALIASES.get(h, h) in SECTION_ORDER]
    order = [SECTION_ORDER.index(h) for h in known]
    if order != sorted(order):
        problems.append(f"body: sections out of the spec's order: {known}")
    return problems


def validate(text: str) -> list[str]:
    try:
        tree, body = split(text)
    except (ValueError, yaml.YAMLError) as exc:
        return [str(exc)]
    problems: list[str] = []
    if tree.get("version") != VERSION:
        problems.append(f"version: {tree.get('version')!r} (expected {VERSION!r})")
    if not isinstance(tree.get("name"), str) or not tree["name"]:
        problems.append("name: missing")
    if "colors" in tree:
        problems.extend(_colors(tree["colors"]))
    if "typography" in tree:
        problems.extend(_typography(tree["typography"]))
    if "rounded" in tree:
        problems.extend(_scale("rounded", tree["rounded"], numbers=False))
    if "spacing" in tree:
        problems.extend(_scale("spacing", tree["spacing"], numbers=True))
    if "motion" in tree:
        problems.extend(_motion(tree["motion"]))
    if "components" in tree:
        problems.extend(_components(tree))
    problems.extend(_body(body))
    return problems
