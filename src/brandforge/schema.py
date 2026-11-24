"""The JSON Schema of brand.yaml (Draft 2020-12): shape only, checked before the model is built.

`brand.schema.json` is generated from the pydantic model (`schema_gen.py`) and committed; a test fails when the two
differ, so the file editors read (`# yaml-language-server: $schema=...`) cannot drift from the code. Rules that need
several fields (contrast, glyph coverage, per-language text keys equal to `languages`, shared light values) stay in
`config.py` and `check.py`.
"""

import json
from functools import cache
from importlib import resources
from typing import cast

from jsonschema import Draft202012Validator
from jsonschema.exceptions import ValidationError

SCHEMA_FILE = "brand.schema.json"


@cache
def load_schema() -> dict[str, object]:
    text = (resources.files("brandforge") / SCHEMA_FILE).read_text(encoding="utf-8")
    return cast("dict[str, object]", json.loads(text))


def _join(parts: object) -> list[str]:
    return [str(part) for part in cast("list[str | int]", list(cast("list[object]", parts)))]


def _describe(error: ValidationError) -> str:
    """One problem line: the YAML path, what is wrong, and the schema path that said so."""
    shown = error
    if error.context:  # an `anyOf` (an optional field): show the deepest branch that is not "must be null"
        branches = [b for b in error.context if b.validator_value != "null"] or list(error.context)
        shown = max(branches, key=lambda b: len(b.absolute_path))
    where = ".".join(_join(shown.absolute_path)) or "brand.yaml"
    schema_path = "#/" + "/".join(_join(shown.absolute_schema_path))
    return f"{where}: {shown.message} (schema {SCHEMA_FILE} {schema_path})"


def schema_problems(document: object) -> list[str]:
    """Problems of a parsed brand.yaml against the schema, one line each; empty when it fits."""
    validator = Draft202012Validator(load_schema())
    # The stubs want a JSON-typed value; a parsed YAML document is one (dates and the like are rejected by type).
    instance = cast("dict[str, str]", document)
    # types-jsonschema leaves the second `iter_errors` overload partly unknown.
    errors = cast("list[ValidationError]", list(validator.iter_errors(instance)))  # pyright: ignore[reportUnknownMemberType]
    return sorted(_describe(error) for error in errors)
