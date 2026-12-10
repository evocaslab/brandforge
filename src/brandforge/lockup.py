"""The text of a lockup master drawn as paths from the kit's font, so it does not depend on the viewer's fonts.

`build` writes the outlined file to `generated/<id>.svg` and derives the lockup's variants from it. The font is
chosen as for the banner (`banner.load_face`), here by each element's `font-weight`. Only plain `<text>` is drawn
(`x`, `y`, `font-size` and `text-anchor` on the element itself, no nested elements); anything else, no usable font
file or a missing glyph keeps the whole file as it is, with the reason in the result.
"""

import html
import re
from dataclasses import dataclass
from pathlib import Path

from .banner import Face, load_faces
from .config import AFTER_LOAD, Asset, Brand

_TEXT = re.compile(r"<text\b(?P<attrs>[^>]*?)(?:/>|>(?P<body>.*?)</text\s*>)", re.DOTALL)
_ATTR = re.compile(r"""([\w:.-]+)\s*=\s*(?:"([^"]*)"|'([^']*)')""")
_ROOT = re.compile(r"<svg\b[^>]*>")
_NUMBER = re.compile(r"[-+]?(?:\d+\.?\d*|\.\d+)(?:px)?")
# Layout set where this module does not look: on a parent element, or in CSS.
_INHERITED = re.compile(r"<(?:svg|g)\b[^>]*\s(?:text-anchor|letter-spacing|font-size)\s*=")
_STYLE = re.compile(r"<style\b[^>]*>(.*?)</style\s*>", re.DOTALL)
# A `text` / `tspan` type selector in any compound (`text.t`, `g text:hover`) stops matching once it is a `<path>`.
_CSS_LAYOUT = re.compile(r"(?<![-\w.#])(?:text|tspan)(?![-\w])[^{};]*\{|font-size|letter-spacing|text-anchor")
_UNSUPPORTED = frozenset(
    {"style", "letter-spacing", "word-spacing", "textLength", "dx", "dy", "rotate", "dominant-baseline",
     "alignment-baseline", "writing-mode", "direction"}
)  # fmt: skip
_CONSUMED = frozenset({"x", "y", "text-anchor", "xml:space"})  # and every font-* attribute
_ANCHOR = {"start": 0.0, "middle": 0.5, "end": 1.0}
_WEIGHTS = {"normal": 400, "bold": 700}


@dataclass(frozen=True)
class Outline:
    svg: str  # the outlined text, or the input unchanged when any problem is set
    no_font: bool = False
    missing: str = ""  # characters the font has no glyph for
    unsupported: str = ""  # what in the markup this module cannot draw


class _Keep(Exception):  # noqa: N818  # not an error: the reason to leave `<text>` alone
    def __init__(self, *, no_font: bool = False, missing: str = "", unsupported: str = "") -> None:
        super().__init__()
        self.no_font, self.missing, self.unsupported = no_font, missing, unsupported


def _number(attrs: dict[str, str], name: str, default: str | None = None) -> float:
    raw = attrs.get(name, default)
    if raw is None or not _NUMBER.fullmatch(raw.strip()):
        raise _Keep(unsupported=f"{name} must be one number on the <text> element")
    return float(raw.strip().removesuffix("px"))


def _runs(faces: list[Face], text: str) -> list[tuple[Face, str]]:
    """`text` cut into runs per font file: a character stays in the current file while that file has it."""
    runs: list[tuple[Face, str]] = []
    for char in text:
        if runs and runs[-1][0].has(char):
            runs[-1] = (runs[-1][0], runs[-1][1] + char)
        else:
            runs.append((next((face for face in faces if face.has(char)), faces[0]), char))
    return runs


def _path(kit: Path, brand: Brand, match: re.Match[str]) -> tuple[str, str]:
    """The `<path>` for one `<text>` element, and its text."""
    attrs = {name: first or second for name, first, second in _ATTR.findall(match.group("attrs"))}
    body = match.group("body") or ""
    if "<" in body:
        raise _Keep(unsupported="an element inside <text>")
    if bad := sorted(_UNSUPPORTED & set(attrs)):
        raise _Keep(unsupported=f"attribute {bad[0]}")
    text = " ".join(html.unescape(body).split())
    if not text:
        return "", ""
    size, x, y = _number(attrs, "font-size"), _number(attrs, "x", "0"), _number(attrs, "y", "0")
    anchor = _ANCHOR.get(attrs.get("text-anchor", "start"))
    weight = attrs.get("font-weight", "normal")
    target = _WEIGHTS.get(weight) or (int(weight) if weight.isdigit() else None)
    if anchor is None or target is None:
        raise _Keep(unsupported="text-anchor or font-weight value")
    faces = load_faces(kit, brand, target)
    if not faces:
        raise _Keep(no_font=True)
    if missing := "".join(
        dict.fromkeys(c for c in text if not c.isspace() and not any(f.has(c) for f in faces))
    ):
        raise _Keep(missing=missing)
    runs = _runs(faces, text)
    cursor = x - anchor * sum(face.width(run, size) for face, run in runs)
    data: list[str] = []
    for face, run in runs:
        data.append(face.path(run, size, cursor, y))
        cursor += face.width(run, size)
    kept = "".join(
        f' {name}="{value.replace(chr(34), "&quot;")}"'
        for name, value in attrs.items()
        if name not in _CONSUMED and not name.startswith("font")
    )
    return f'<path{kept} d="{"".join(data)}"/>', text


def _named(svg: str, name: str) -> str:
    """`svg` with `role="img"` on the root, and a label and title when it has none."""
    root = _ROOT.search(svg)
    if root is None:
        return svg
    opening = root.group(0)
    label = html.escape(name)
    added = "" if "role=" in opening else ' role="img"'
    title = ""
    if "aria-label" not in opening and "<title" not in svg:
        added += f' aria-label="{label}"'
        title = f"<title>{label}</title>"
    new = opening[: len("<svg")] + added + opening[len("<svg") :]
    return svg[: root.start()] + new + title + svg[root.end() :]


def outline(kit: Path, brand: Brand, svg: str) -> Outline:
    """Every `<text>` of `svg` as paths; unchanged (with the reason) when one of them cannot be drawn."""
    if _TEXT.search(svg) is None:
        return Outline(svg)
    texts: list[str] = []

    def swap(match: re.Match[str]) -> str:
        path, text = _path(kit, brand, match)
        texts.append(text)
        return path

    if _INHERITED.search(svg) or any(_CSS_LAYOUT.search(css) for css in _STYLE.findall(svg)):
        return Outline(svg, unsupported="font size or text layout set on a parent element or in CSS")
    try:
        drawn = _TEXT.sub(swap, svg)
    except _Keep as keep:
        return Outline(svg, keep.no_font, keep.missing, keep.unsupported)
    return Outline(_named(drawn, " ".join(filter(None, texts))))


def has_text(svg: str) -> bool:
    return _TEXT.search(svg) is not None


def _read(kit: Path, rel: str) -> str:
    try:
        return (kit / rel).read_text(encoding="utf-8")
    except OSError, UnicodeDecodeError:
        return ""  # `check` and `build` report the unreadable master themselves


def of_asset(kit: Path, brand: Brand, asset: Asset) -> list[tuple[str, Outline]]:
    """(file, result) for each master of a lockup asset that has `<text>`; empty for other forms."""
    if asset.form != "lockup":
        return []
    masters = [(rel, _read(kit, rel)) for rel in (asset.path, asset.dark_path) if rel is not None]
    return [(rel, outline(kit, brand, svg)) for rel, svg in masters if has_text(svg)]


def drawn(kit: Path, brand: Brand, asset: Asset, svg: str) -> str:
    """`svg` (a master of `asset`) as `build` uses it: a lockup's text as paths when it can be drawn."""
    return outline(kit, brand, svg).svg if asset.form == "lockup" else svg


def _mark(kit: Path, brand: Brand) -> None:
    """Point the lockup assets whose master text is drawn as paths at the generated file."""
    for asset in brand.assets:
        for rel, result in of_asset(kit, brand, asset):
            if rel == asset.path and not has_text(result.svg):
                asset.mark_outlined()


AFTER_LOAD.append(_mark)
