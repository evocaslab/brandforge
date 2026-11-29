"""`brandforge book --folio DIR`: the brand book as a folio fragment pair (manifest `folio_fragment: 1`).

folio includes `<id>.fragment.html` into an overview tab with `- include: {id: brand}`. Its rules: no document parts,
no script, iframe, object, embed, base, meta or link, no `on*` attribute; every id starts with `<id>-`; in-fragment
links resolve; the listed sections are `<section id>` elements; headings start at `heading_base` (3, the tab holds the
h2). The CSS goes to `<id>.tokens.css` and the fonts are listed by hash (folio writes one `@font-face` per file); the
sources are listed by hash so folio reports a stale fragment after an edit. Paths are relative to the page folder and
may not leave it: a font outside it is copied to `fonts/`, a source outside it is not listed (and a note says so).
"""

import hashlib
import json
import re
from dataclasses import dataclass, field
from html import unescape
from pathlib import Path

from . import __version__
from .config import BRAND_FILE, Brand
from .fonts import font_files, locate
from .preview import _Page, _text_for, fragment_parts  # pyright: ignore[reportPrivateUsage]
from .preview_text import UI

FRAGMENT_VERSION = 1
HEADING_BASE = 3
FONT_DIR = "fonts"
_ID = re.compile(r"^[a-z0-9]+(?:-[a-z0-9]+)*$")
_FAMILY = re.compile(r"^[\w -]+$")
_SPAN = re.compile(r'<span data-lang="([^"]+)" lang="\1">(.*?)</span>', re.DOTALL)
_TAG = re.compile(r"<[^>]+>")


@dataclass
class FolioOutput:
    """The files to write, relative to the page folder, and notes for the user."""

    files: dict[str, bytes] = field(default_factory=dict[str, bytes])
    notes: list[str] = field(default_factory=list[str])


def _sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _rel(path: Path, out: Path) -> str | None:
    """`path` relative to `out` with forward slashes, or None when it is not inside `out`."""
    resolved, root = path.resolve(), out.resolve()
    return resolved.relative_to(root).as_posix() if resolved.is_relative_to(root) else None


def _plain(html: str) -> str:
    return " ".join(unescape(_TAG.sub("", html)).split())


def _sections(html: str, frag_id: str, codes: tuple[str, ...]) -> list[dict[str, object]]:
    """Every `<section id="<id>-…">` that opens with a heading: id, title per language, level."""
    pattern = re.compile(rf'<section id="({re.escape(frag_id)}-[^"]+)"><h([1-6])[^>]*>(.*?)</h\2>', re.DOTALL)
    out: list[dict[str, object]] = []
    for match in pattern.finditer(html):
        spans = {code: _plain(text) for code, text in _SPAN.findall(match.group(3))}
        plain = _plain(match.group(3))
        title = {code: spans.get(code) or plain for code in codes}
        out.append({"id": match.group(1), "title": title, "level": int(match.group(2))})
    return out


def _source_paths(kit: Path, brand: Brand) -> list[Path]:
    """The kit files the book reads: brand.yaml, the masters, the book section files and the fonts."""
    rels = [BRAND_FILE]
    for asset in brand.assets:
        rels += [asset.path, *([asset.dark_path] if asset.dark_path else [])]
    for section in brand.book.sections:
        rels += list(section.files.values())
    rels += [file.path for _, _, file in font_files(brand)]
    paths: list[Path] = []
    for rel in dict.fromkeys(rels):
        path = locate(kit, rel, brand.family_dirs)
        if path is not None and path.is_file():
            paths.append(path)
    return paths


def _fonts(kit: Path, brand: Brand, out: Path, result: FolioOutput) -> list[dict[str, object]]:
    fonts: list[dict[str, object]] = []
    seen: set[str] = set()
    for _, font, file in font_files(brand):
        path = locate(kit, file.path, brand.family_dirs)
        if path is None or not path.is_file():
            continue
        weight = str(file.weight)
        if not weight.isdigit() or not _FAMILY.match(font.family):
            result.notes.append(
                f"font {file.path} not listed: folio takes one numeric weight and a plain family name"
            )
            continue
        data = path.read_bytes()
        digest = _sha256(data)
        if digest in seen:
            continue
        seen.add(digest)
        rel = _rel(path, out)
        if rel is None:
            rel = f"{FONT_DIR}/{path.name}"
            if rel in result.files:
                result.notes.append(f"font {file.path} not listed: {rel} is taken by another font")
                continue
            result.files[rel] = data
        entry: dict[str, object] = {"family": font.family, "weight": int(weight)}
        if file.style != "normal":
            entry["style"] = file.style
        entry |= {"file": rel, "sha256": digest}
        fonts.append(entry)
    if any(file.unicode_range for _, _, file in font_files(brand)):
        result.notes.append(
            "folio writes @font-face without unicode-range; subset files of one weight overlap"
        )
    return fonts


def render_folio(kit: Path, brand: Brand, out: Path, frag_id: str = "brand") -> FolioOutput:
    """The fragment pair, its tokens CSS and any copied fonts for the page folder `out`. Reads, writes nothing."""
    if not _ID.match(frag_id):
        msg = f"fragment id {frag_id!r} must be lower-case letters, digits and single dashes"
        raise ValueError(msg)
    result = FolioOutput()
    page = _Page(brand, idp=f"{frag_id}-", scripted=False, embed_fonts=False)
    inner, style = fragment_parts(
        kit, page, lang_attr="lang", theme_attr="data-theme", heading_shift=HEADING_BASE - 2
    )
    html = (
        f'<section class="bk-book" id="{frag_id}-book" aria-labelledby="{frag_id}-title">{inner}</section>\n'
    )
    tokens = f"{frag_id}.tokens.css"
    sources: list[dict[str, str]] = []
    outside = 0
    for path in _source_paths(kit, brand):
        rel = _rel(path, out)
        if rel is None:
            outside += 1
            continue
        sources.append({"path": rel, "sha256": _sha256(path.read_bytes())})
    if outside:
        result.notes.append(
            f"{outside} source file(s) outside {out} are not listed: folio cannot report the fragment stale after "
            "they change (put the page folder above the kit)"
        )
    fonts = _fonts(kit, brand, out, result)
    manifest: dict[str, object] = {
        "folio_fragment": FRAGMENT_VERSION,
        "id": frag_id,
        "generator": {"name": "brandforge", "version": __version__},
        "languages": list(brand.codes),
        "title": {code: f"{brand.name[code]} · {_text_for(UI, code)['page_title']}" for code in brand.codes},
        "lang_attr": "data-lang",
        "theme_attr": "data-theme",
        "heading_base": HEADING_BASE,
        "sections": _sections(html, frag_id, brand.codes),
        "tokens_css": tokens,
        "fonts": fonts,
        "sources": sources,
    }
    result.files[f"{frag_id}.fragment.html"] = html.encode()
    result.files[f"{frag_id}.fragment.json"] = (
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n"
    ).encode()
    result.files[tokens] = (style + "\n").encode()
    return result


def write_folio(result: FolioOutput, out: Path) -> list[str]:
    """Write the files whose bytes changed; returns the written paths (relative)."""
    written: list[str] = []
    for rel, data in sorted(result.files.items()):
        target = out / rel
        if target.is_file() and target.read_bytes() == data:
            continue
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
        written.append(rel)
    return written
