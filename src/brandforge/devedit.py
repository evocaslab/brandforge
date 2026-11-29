"""`brandforge dev ...`: edit the `development:` block of brand.yaml in one command.

Only the `development:` block is rewritten (key order stays as written; new entries go last), the rest of the file is
kept byte for byte, comments included. The result is validated as a whole before anything is written.
"""

import json
import re
from collections.abc import Callable
from datetime import datetime
from pathlib import Path
from typing import cast

import yaml

from .config import BRAND_FILE, ConfigError, parse_brand

_TOP_KEY = re.compile(r"^[^\s#-]")
_BLOCK = "development:"


class DevEditError(Exception):
    """The edit is not possible or would make brand.yaml invalid; nothing was written."""


def _today() -> str:
    return datetime.now().astimezone().date().isoformat()


def _split(text: str) -> tuple[str, str, str]:
    """Text before the `development:` block, the block, and what follows (leading comments stay with the next key)."""
    lines = text.splitlines(keepends=True)
    start = next((i for i, line in enumerate(lines) if line.startswith(_BLOCK)), None)
    if start is None:
        return text, "", ""
    end = next((i for i in range(start + 1, len(lines)) if _TOP_KEY.match(lines[i])), len(lines))
    while end - 1 > start and (not lines[end - 1].strip() or lines[end - 1].startswith("#")):
        end -= 1
    return "".join(lines[:start]), "".join(lines[start:end]), "".join(lines[end:])


def _block_data(block: str) -> dict[str, object]:
    if not block:
        return {"items": []}
    loaded = cast("dict[str, object]", yaml.safe_load(block))
    return cast("dict[str, object]", json.loads(json.dumps(loaded[_BLOCK[:-1]], default=str)))


def _items(data: dict[str, object]) -> list[dict[str, object]]:
    return cast("list[dict[str, object]]", data["items"])


def _item(data: dict[str, object], item_id: str) -> dict[str, object]:
    found = next((i for i in _items(data) if i.get("id") == item_id), None)
    if found is None:
        known = ", ".join(str(i.get("id")) for i in _items(data)) or "none"
        msg = f"no development item {item_id!r} (known: {known}); add it with `brandforge dev add-item`"
        raise DevEditError(msg)
    return found


def _render(data: dict[str, object]) -> str:
    return yaml.safe_dump(
        {_BLOCK[:-1]: data}, sort_keys=False, allow_unicode=True, width=110, default_flow_style=False
    )


type Change = Callable[[dict[str, object]], None]


def edit(kit: Path, change: Change) -> None:
    """Apply `change` to the block's data, validate the whole file, then write it (only when it differs)."""
    path = kit / BRAND_FILE
    text = path.read_text(encoding="utf-8")
    before, block, after = _split(text)
    data = _block_data(block)
    change(data)
    if not before.endswith("\n\n") and before:
        before = before.rstrip("\n") + "\n\n"
    new_text = before + _render(data) + (("\n" + after.lstrip("\n")) if after else "")
    try:
        parse_brand(new_text, path)
    except ConfigError as exc:
        raise DevEditError("; ".join(exc.problems)) from exc
    if new_text != text:
        path.write_text(new_text, encoding="utf-8")


def add_item(kit: Path, item_id: str, *, kind: str, title: str, status: str, codes: tuple[str, ...]) -> None:
    def change(data: dict[str, object]) -> None:
        if any(i.get("id") == item_id for i in _items(data)):
            msg = f"development item {item_id!r} already exists"
            raise DevEditError(msg)
        _items(data).append(
            {
                "id": item_id,
                "title": dict.fromkeys(codes, title),
                "kind": kind,
                "status": status,
                "variants": [],
                "comments": [],
            }
        )

    edit(kit, change)


def add_variant(
    kit: Path,
    item_id: str,
    variant_id: str,
    *,
    label: str,
    author: str,
    source: tuple[str, object],
    when: str | None,
    pick: bool,
) -> None:
    def change(data: dict[str, object]) -> None:
        item = _item(data, item_id)
        variants = cast("list[dict[str, object]]", item.setdefault("variants", []))
        if any(v.get("id") == variant_id for v in variants):
            msg = f"variant {variant_id!r} already exists in {item_id!r}"
            raise DevEditError(msg)
        variants.append(
            {
                "id": variant_id,
                "label": label,
                "author": author,
                "date": when or _today(),
                source[0]: source[1],
            }
        )
        if pick:
            item["pick"] = variant_id

    edit(kit, change)


def add_comment(
    kit: Path,
    item_id: str,
    *,
    author: str,
    text: str,
    reply_to: str | None,
    when: str | None,
) -> str:
    """Append a comment; returns its generated id (`c1`, `c2`, ...)."""
    made: list[str] = []

    def change(data: dict[str, object]) -> None:
        item = _item(data, item_id)
        comments = cast("list[dict[str, object]]", item.setdefault("comments", []))
        numbers = [int(m.group(1)) for c in comments if (m := re.fullmatch(r"c(\d+)", str(c.get("id", ""))))]
        comment_id = f"c{max(numbers, default=len(comments)) + 1}"
        entry: dict[str, object] = {
            "id": comment_id,
            "author": author,
            "date": when or _today(),
            "text": text,
        }
        if reply_to:
            entry["reply_to"] = reply_to
        comments.append(entry)
        made.append(comment_id)

    edit(kit, change)
    return made[0]


def set_status(kit: Path, item_id: str, status: str, *, became: str | None) -> None:
    def change(data: dict[str, object]) -> None:
        item = _item(data, item_id)
        item["status"] = status
        if status == "chosen":
            if became is not None:
                item["became"] = became
        else:
            item.pop("became", None)

    edit(kit, change)
