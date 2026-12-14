"""`brandforge migrate`: rewrite a schema-1 `brand.yaml` as the grouped `schema: 2` shape.

The conversion is mechanical and proven before anything is written: the new text is parsed back and must give the same
internal model as the old file. YAML comments are not carried over (the old file is in git); there is no palette to
invent, so role colours stay literals. Schema 2 is pre-release until the first public tag.
"""

import difflib
from dataclasses import dataclass
from pathlib import Path
from typing import cast

import yaml

from .config import BRAND_FILE, ConfigError, _unbool_keys, parse_brand  # pyright: ignore[reportPrivateUsage]
from .inherit import EXTENDS_KEY
from .schema import schema_version

HEADER = (
    "# brand.yaml, schema 2 (pre-release). Migrated by `brandforge migrate`; comments of the schema-1 file are\n"
    "# not carried over (see git history).\n"
)
IDENTITY_KEYS = ("name", "tagline", "mission", "vision")


class MigrateError(Exception):
    """The kit cannot be migrated; nothing was written."""


@dataclass(frozen=True)
class Migration:
    path: Path
    already: bool  # the file is already schema 2
    old: str
    new: str
    written: bool

    @property
    def changed(self) -> bool:
        return self.old != self.new

    def diff(self) -> str:
        lines = difflib.unified_diff(
            self.old.splitlines(keepends=True),
            self.new.splitlines(keepends=True),
            fromfile=f"{self.path} (schema 1)",
            tofile=f"{self.path} (schema 2)",
        )
        return "".join(lines)


def to_schema_2(document: dict[str, object]) -> dict[str, object]:
    """A schema-1 document (keys already normalised by `_unbool_keys`) as the grouped schema-2 document."""
    get = document.get
    tokens: dict[str, object] = {"colour": document["roles"]}
    type_tokens: dict[str, object] = {}
    if get("fonts"):
        type_tokens["families"] = document["fonts"]
    if get("required_chars") is not None:
        type_tokens["required_chars"] = document["required_chars"]
    if type_tokens:
        tokens["type"] = type_tokens
    if get("tokens"):
        tokens["custom"] = document["tokens"]
    if get("colour_map"):
        tokens["colour_map"] = document["colour_map"]
    out: dict[str, object] = {
        "schema": 2,
        **({"profile": document["profile"]} if "profile" in document else {}),
        "languages": document["languages"],
        "default_language": document["default_language"],
        "identity": {key: document[key] for key in IDENTITY_KEYS}
        | {key: document[key] for key in ("values", "voice") if get(key)},
        "tokens": tokens,
        "assets": document["assets"],
    }
    if outputs := _outputs(document):
        out["outputs"] = outputs
    checks = {key: document[key] for key in ("pairs", "cvd", "budgets") if get(key) not in (None, [], {})}
    if checks:
        out["checks"] = checks
    if get("book"):
        out["book"] = _background_for_on(document["book"])
    out.update({key: document[key] for key in ("development", "legal") if get(key)})
    return out


def _outputs(document: dict[str, object]) -> dict[str, object]:
    """The schema-2 `outputs` block: `icons.background_role` and `exports` (empty when the file has neither)."""
    icons = cast("dict[str, object]", document.get("icons") or {})
    outputs: dict[str, object] = {}
    if "background_role" in icons:
        outputs["app_icons"] = {"background_role": icons["background_role"]}
    if document.get("exports"):
        outputs["exports"] = document["exports"]
    return outputs


def _background_for_on(node: object) -> object:
    """The usage rules' `on:` alias becomes the canonical `background:` key."""
    if isinstance(node, dict):
        mapping = cast("dict[str, object]", node)
        return {("background" if k == "on" else k): _background_for_on(v) for k, v in mapping.items()}
    if isinstance(node, list):
        return [_background_for_on(v) for v in cast("list[object]", node)]
    return node


def render(document: dict[str, object]) -> str:
    body = yaml.safe_dump(document, sort_keys=False, allow_unicode=True, width=110, default_flow_style=False)
    return HEADER + body


def migrate(kit: Path, *, dry_run: bool = False) -> Migration:
    """Migrate `<kit>/brand.yaml` to schema 2 (a no-op for a schema-2 file); `dry_run` writes nothing."""
    path = kit / BRAND_FILE
    old = path.read_text(encoding="utf-8")
    try:
        raw: object = yaml.safe_load(old)
    except yaml.YAMLError as exc:
        msg = f"{path}: not valid YAML: {exc}"
        raise MigrateError(msg) from exc
    if not isinstance(raw, dict):
        msg = f"{path}: must be a mapping at the top level"
        raise MigrateError(msg)
    document = cast("dict[str, object]", _unbool_keys(cast("dict[object, object]", raw)))
    if document.get(EXTENDS_KEY) is not None:  # the kit and its family must change schema together
        msg = (
            f"{path}: a kit with `extends:` is not migrated; convert it and its family files together by hand"
        )
        raise MigrateError(msg)
    version = schema_version(document)
    if document.get("schema") == version == 2:
        parse_or_fail(old, path)
        return Migration(path, already=True, old=old, new=old, written=False)
    if document.get("schema") != 1:
        msg = f"{path}: `schema` is {document.get('schema')!r}; only schema 1 can be migrated"
        raise MigrateError(msg)
    before = parse_or_fail(old, path)
    new = render(to_schema_2(document))
    if parse_or_fail(new, path) != before:  # the proof: both files give the same internal model
        msg = f"{path}: the migrated file does not read back as the same brand (a bug); nothing written"
        raise MigrateError(msg)
    if not dry_run:
        path.write_text(new, encoding="utf-8")
    return Migration(path, already=False, old=old, new=new, written=not dry_run)


def parse_or_fail(text: str, path: Path) -> object:
    try:
        return parse_brand(text)
    except ConfigError as exc:
        msg = f"{path}: not a valid brand.yaml, fix it first (`brandforge check`): {'; '.join(exc.problems)}"
        raise MigrateError(msg) from exc
