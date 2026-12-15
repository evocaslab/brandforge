"""`extends:` in brand.yaml: a kit inherits a family brand file and overrides parts of it.

Pure functions only (the file reader is passed in), so the rules have table tests and other tools can copy them:

- `merge(base, override)`: maps merge by key, recursively; scalars and lists replace (no list append); an explicit
  `null` unsets a key. Unknown keys are not judged here: the merged document goes through the normal schema and model
  checks, so a typo in a child or a family is an error of the kit.
- `rebase(document, version, prefix)`: a file path written in a family file is relative to that file's directory. Before
  the merge, every path-bearing value of the family document is rewritten relative to the child kit's directory
  (`masters/mark.svg` in `../family/brand.yaml` becomes `../family/masters/mark.svg`), so every later reader opens
  `kit / path` as for a normal kit. Paths under `generated/` are not rebased: they name the output of the kit being
  built, which always goes to the child's own `generated/`.
- `resolve(document, path, root, read)`: follows the chain (a family may extend another), refuses a URL, an absolute path, a
  parent outside `root` (the repo), a missing parent, a cycle and a parent with another `schema` version. It returns
  the merged document and the family directories (relative to the kit) where inherited files may live.
"""

import os
import posixpath
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path
from typing import cast

EXTENDS_KEY = "extends"
# The same values as `config.GENERATED_DIR` and `config.SCHEMA_GROUPED` (config imports this module; a test pins them).
GENERATED_DIR = "generated"
SCHEMA_GROUPED = 2

type Document = dict[str, object]
type Reader = Callable[[Path], Document]


class ExtendsError(ValueError):
    """The `extends:` chain cannot be followed (bad value, missing parent, cycle, outside the repo, schema mismatch)."""


@dataclass(frozen=True)
class Resolved:
    document: Document  # the merged document; `extends` is the kit's own value
    family_dirs: tuple[str, ...]  # family directories relative to the kit, nearest first ("../family")


def merge(base: object, override: object) -> object:
    """`override` on top of `base`: maps merge by key, recursively; anything else replaces; `None` unsets a key."""
    if not isinstance(override, dict):
        return override
    out: dict[object, object] = dict(cast("dict[object, object]", base)) if isinstance(base, dict) else {}
    for key, value in cast("dict[object, object]", override).items():
        if value is None:
            out.pop(key, None)
        else:
            out[key] = merge(out.get(key), value)  # a map merges; anything else replaces (first line)
    return out


def _rebased(value: object, prefix: str) -> object:
    if not isinstance(value, str) or not value:
        return value
    rel = value.replace("\\", "/")
    if rel.startswith(("/", f"{GENERATED_DIR}/")) or ":" in rel.split("/")[0]:
        return value  # absolute or a URL: the checks refuse it as they would in the family; generated/: the kit's own
    return posixpath.normpath(posixpath.join(prefix, rel))


def _map(node: object, key: str, prefix: str) -> None:
    if isinstance(node, dict):
        mapping = cast("dict[str, object]", node)
        if key in mapping:
            mapping[key] = _rebased(mapping[key], prefix)


def _items(node: object) -> list[object]:
    return list(cast("list[object]", node)) if isinstance(node, list) else []


def _values(node: object) -> list[object]:
    return list(cast("dict[str, object]", node).values()) if isinstance(node, dict) else []


def _get(node: object, *keys: str) -> object:
    for key in keys:
        if not isinstance(node, dict):
            return None
        node = cast("dict[str, object]", node).get(key)
    return node


def _copy(node: object) -> object:
    if isinstance(node, dict):
        return {k: _copy(v) for k, v in cast("dict[object, object]", node).items()}
    if isinstance(node, list):
        return [_copy(v) for v in cast("list[object]", node)]
    return node


def rebase(document: Document, version: int, prefix: str) -> Document:
    """A copy of a family document with every file path made relative to the kit (`prefix`: family dir from the kit).

    Path-bearing fields: `assets[].path` and `dark_path`, font `files[].path` and `license_file`, `legal.license_file`
    and `legal.assets.*.license_file`, `book.downloads[].path`, `book.sections[].files.*`,
    `development.items[].variants[].path`.
    """
    out = cast("Document", _copy(document))
    if prefix not in ("", "."):
        for node, key in _path_slots(out, version):
            _map(node, key, prefix)
    return out


def _path_slots(document: Document, version: int) -> list[tuple[object, str]]:
    """Every (mapping, key) of a document that may hold a file path (see `rebase`)."""
    assets = _items(document.get("assets"))
    slots: list[tuple[object, str]] = [(a, k) for a in assets for k in ("path", "dark_path")]
    families = _values(
        _get(document, "tokens", "type", "families") if version == SCHEMA_GROUPED else document.get("fonts")
    )
    slots += [(font, "license_file") for font in families]
    slots += [(file, "path") for font in families for file in _items(_get(font, "files"))]
    legal = document.get("legal")
    slots += [(legal, "license_file"), *((o, "license_file") for o in _values(_get(legal, "assets")))]
    slots += [(d, "path") for d in _items(_get(document, "book", "downloads"))]
    for section in _items(_get(document, "book", "sections")):
        files = _get(section, "files")
        slots += [(files, code) for code in _values_keys(files)]
    items = _items(_get(document, "development", "items"))
    slots += [(v, "path") for item in items for v in _items(_get(item, "variants"))]
    return slots


def _values_keys(node: object) -> list[str]:
    return list(cast("dict[str, object]", node)) if isinstance(node, dict) else []


def extends_problem(value: object) -> str | None:
    """Why an `extends:` value is refused, or None: a relative path to a file in the repo, no URL, not absolute."""
    if not isinstance(value, str) or not value.strip():
        return "must be a relative path to a family brand file"
    rel = value.replace("\\", "/")
    if "://" in rel or ":" in rel.split("/")[0]:
        return f"{value!r} is a URL or has a drive letter; vendor the family file into the repo and name its path"
    if rel.startswith("/"):
        return f"{value!r} is absolute; name the family file relative to this brand.yaml"
    return None


def _norm(path: Path) -> Path:
    return Path(os.path.normpath(path))


def _shown(path: Path, root: Path) -> str:
    return path.relative_to(root).as_posix() if path.is_relative_to(root) else str(path)


def resolve(document: Document, path: Path, root: Path, read: Reader) -> Resolved:
    """`document` (read from `path`) with its `extends:` chain merged in.

    `path` and `root` are absolute; `read` parses a family file and raises `OSError` when it cannot be read.
    """
    return _resolve(_norm(path), _norm(root), read, (), document)


def _without_values(document: Document) -> Document:
    """A family's `values` are implied in its kits, never copied: a kit lists only its own (1-5)."""
    document.pop("values", None)
    identity = document.get("identity")
    if isinstance(identity, dict):
        cast("dict[str, object]", identity).pop("values", None)
    return document


def _resolve(path: Path, root: Path, read: Reader, chain: tuple[Path, ...], document: Document) -> Resolved:
    value = document.get(EXTENDS_KEY)
    if value is None:
        return Resolved(document, ())
    here = _shown(path, root)
    if (problem := extends_problem(value)) is not None:
        msg = f"{here}: {problem}"
        raise ExtendsError(msg)
    parent = _norm(path.parent / cast("str", value))
    if not parent.is_relative_to(root):
        msg = f"{here}: {value!r} leaves the repository ({root}); vendor the family file into the repo"
        raise ExtendsError(msg)
    seen = (*chain, path)
    if parent in seen:
        loop = " -> ".join(_shown(p, root) for p in (*seen[seen.index(parent) :], parent))
        msg = f"{here}: the extends chain is a cycle: {loop}"
        raise ExtendsError(msg)
    try:
        parent_document = read(parent)
    except OSError as exc:
        msg = f"{here}: the family file {value!r} ({_shown(parent, root)}) cannot be read: {exc.strerror or exc}"
        raise ExtendsError(msg) from exc
    if parent_document.get("schema") != document.get("schema"):
        msg = (
            f"{here}: `schema` is {document.get('schema')!r} but the family file {_shown(parent, root)} has "
            f"{parent_document.get('schema')!r}; a kit and its family must use the same schema version"
        )
        raise ExtendsError(msg)
    inherited = _resolve(parent, root, read, seen, parent_document)
    prefix = Path(os.path.relpath(parent.parent, path.parent)).as_posix()
    version = document.get("schema")
    rebased = _without_values(rebase(inherited.document, version if isinstance(version, int) else 1, prefix))
    merged = cast("Document", merge(rebased, document))
    dirs = (prefix, *(posixpath.normpath(posixpath.join(prefix, d)) for d in inherited.family_dirs))
    return Resolved(merged, tuple(dict.fromkeys(d for d in dirs if d != ".")))
