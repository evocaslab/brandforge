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

SCHEMA_FILE = "brand.schema.json"  # schema: 1 (the flat shape)
SCHEMA_FILE_2 = "brand.schema-2.json"  # schema: 2 (grouped shape, pre-release)
SCHEMA_FILES = {1: SCHEMA_FILE, 2: SCHEMA_FILE_2}


def schema_version(document: object) -> int:
    """The file's `schema:` value when it is a known version, else 1 (the schema-1 file then names the error)."""
    if not isinstance(document, dict):
        return 1
    declared = cast("dict[str, object]", document).get("schema")
    return declared if isinstance(declared, int) and declared in SCHEMA_FILES else 1


@cache
def load_schema(version: int = 1) -> dict[str, object]:
    text = (resources.files("evocaslab_brandkit") / SCHEMA_FILES[version]).read_text(encoding="utf-8")
    return cast("dict[str, object]", json.loads(text))


def _join(parts: object) -> list[str]:
    return [str(part) for part in cast("list[str | int]", list(cast("list[object]", parts)))]


def _describe(error: ValidationError, file: str) -> str:
    """One problem line: the YAML path, what is wrong, and the schema path that said so."""
    shown = error
    if error.context:  # an `anyOf` (an optional field): show the deepest branch that is not "must be null"
        branches = [b for b in error.context if b.validator_value != "null"] or list(error.context)
        shown = max(branches, key=lambda b: len(b.absolute_path))
    where = ".".join(_join(shown.absolute_path)) or "brand.yaml"
    schema_path = "#/" + "/".join(_join(shown.absolute_schema_path))
    return f"{where}: {shown.message} (schema {file} {schema_path})"


def schema_problems(document: object) -> list[str]:
    """Problems of a parsed brand.yaml against the schema, one line each; empty when it fits."""
    version = schema_version(document)
    validator = Draft202012Validator(load_schema(version))
    # The stubs want a JSON-typed value; a parsed YAML document is one (dates and the like are rejected by type).
    instance = cast("dict[str, str]", document)
    # types-jsonschema leaves the second `iter_errors` overload partly unknown.
    errors = cast("list[ValidationError]", list(validator.iter_errors(instance)))  # pyright: ignore[reportUnknownMemberType]
    return sorted(_describe(error, SCHEMA_FILES[version]) for error in errors)
