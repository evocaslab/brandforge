"""One validator per registered export format: the contract test (`test_exporters.py`) fails for an exporter without one.

A validator takes what the exporter rendered (kit-relative path -> text) and returns the problems found; an empty list
means every file is valid for the spec version the exporter targets. Add the entry with the exporter.
"""

import json
import re
from collections.abc import Callable
from typing import cast

import yaml

from brandforge.exporters import brand_yml, design_md, dtcg, vale
from tests.brand_yml import validate as validate_brand_yml
from tests.design_md import validate as validate_design_md
from tests.dtcg import validate as validate_dtcg

type Validator = Callable[[dict[str, str]], list[str]]


def _dtcg(files: dict[str, str]) -> list[str]:
    return validate_dtcg(json.loads(files[dtcg.OUTPUT]))


def _brand_yml(files: dict[str, str]) -> list[str]:
    return validate_brand_yml(yaml.safe_load(files[brand_yml.OUTPUT]))


def _vale_rule(path: str, text: str) -> list[str]:
    """A Vale 3 rule file (https://vale.sh/docs/checks/substitution, .../existence): the keys each `extends` needs."""
    raw: object = yaml.safe_load(text)
    if not isinstance(raw, dict):
        return [f"{path}: not a YAML mapping"]
    rule = cast("dict[str, object]", raw)
    problems: list[str] = []
    if rule.get("level") not in {"suggestion", "warning", "error"}:
        problems.append(f"{path}: level {rule.get('level')!r}")
    if not isinstance(rule.get("message"), str) or not rule["message"]:
        problems.append(f"{path}: no message")
    if not isinstance(rule.get("ignorecase", False), bool):
        problems.append(f"{path}: ignorecase is not a boolean")
    patterns, problem = _vale_patterns(rule)
    if problem:
        return [*problems, f"{path}: {problem}"]
    for item in patterns:
        try:
            _ = re.compile(item)
        except re.error as exc:
            problems.append(f"{path}: pattern {item!r}: {exc}")
    return problems


def _vale_patterns(rule: dict[str, object]) -> tuple[list[str], str]:
    """The patterns of a substitution or existence rule, or the problem with them."""
    extends = rule.get("extends")
    if extends == "substitution":
        swap = rule.get("swap")
        pairs = cast("dict[object, object]", swap) if isinstance(swap, dict) else {}
        if pairs and all(isinstance(k, str) and k and isinstance(v, str) and v for k, v in pairs.items()):
            return [str(k) for k in pairs], ""
        return [], "swap must map non-empty patterns to non-empty replacements"
    if extends == "existence":
        tokens = rule.get("tokens")
        items = cast("list[object]", tokens) if isinstance(tokens, list) else []
        if items and all(isinstance(t, str) and t for t in items):
            return [str(t) for t in items], ""
        return [], "tokens must be a non-empty list of patterns"
    return [], f"extends {extends!r} (expected substitution or existence)"


def _vale(files: dict[str, str]) -> list[str]:
    problems: list[str] = []
    for path, text in files.items():
        if path.endswith(".yml"):
            problems.extend(_vale_rule(path, text))
        elif path == vale.ACCEPT:
            lines = text.splitlines()
            if not lines or any(not line.strip() for line in lines):
                problems.append(f"{path}: one non-empty entry per line")
        else:
            problems.append(f"{path}: unexpected file")
    return problems


def _design_md(files: dict[str, str]) -> list[str]:
    unexpected = [f"{path}: unexpected file" for path in files if path != design_md.OUTPUT]
    return [*unexpected, *validate_design_md(files[design_md.OUTPUT])]


VALIDATORS: dict[str, Validator] = {
    dtcg.NAME: _dtcg,
    brand_yml.NAME: _brand_yml,
    vale.NAME: _vale,
    design_md.NAME: _design_md,
}
