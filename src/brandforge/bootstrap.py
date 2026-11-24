"""`brandforge init --from DIR`: start a kit from the brand assets an app already has.

It scans the usual public/static folders for an SVG favicon and logo, a web manifest and `index.html`, copies the SVGs
into `brand/masters/`, and writes the sample `brand.yaml` with the guessed name and colours. Every guess is returned
as a line so the caller can print what was found and what fell back to the sample.
"""

import json
import re
from dataclasses import dataclass, field
from pathlib import Path
from typing import cast

from .config import BRAND_FILE, KIT_DIR
from .scaffold import init_kit

SCAN_DIRS = ("public", "static", "assets", "src/assets", "web", "app", "site")
SKIP = frozenset({"node_modules", ".git", ".venv", "target", "dist", "build", ".worktrees", KIT_DIR})
MAX_SVG_BYTES = 64_000
SAMPLE_NAME = "Example Co"
SAMPLE_PRIMARY = ("#0F766E", "#5EEAD4")
SAMPLE_PAPER = ("#FFFFFF", "#0B1F1E")
_HEX = re.compile(r"#(?:[0-9a-fA-F]{6}|[0-9a-fA-F]{3})\b")
_TITLE = re.compile(r"<title[^>]*>([^<]+)</title>", re.IGNORECASE)
_THEME = re.compile(
    r"""<meta[^>]+name=["']theme-color["'][^>]+content=["'](#[0-9a-fA-F]{3,6})["']""", re.IGNORECASE
)
_NEUTRAL = frozenset({"#000000", "#ffffff", "#000", "#fff"})
SLOT_NAMES = {
    "small-mark": ("favicon", "icon-small"),
    "mark": ("logo", "mark", "icon", "brand"),
    "maskable": ("maskable",),
    "circle-safe": ("avatar", "circle"),
}


@dataclass
class Guess:
    written: list[Path] = field(default_factory=list)
    notes: list[str] = field(default_factory=list)


def _candidates(root: Path) -> list[Path]:
    """SVG files in the scan folders (and one level below), skipping vendor folders."""
    found: list[Path] = []
    for name in SCAN_DIRS:
        base = root / name
        if not base.is_dir():
            continue
        for depth_glob in ("*.svg", "*/*.svg", "*/public/*.svg", "*/*/*.svg"):
            found.extend(
                p
                for p in base.glob(depth_glob)
                if not (SKIP & set(p.relative_to(root).parts)) and 0 < p.stat().st_size <= MAX_SVG_BYTES
            )
    return sorted(set(found), key=lambda p: (len(p.parts), str(p)))


def _pick(files: list[Path], words: tuple[str, ...]) -> Path | None:
    for word in words:
        for path in files:
            if word in path.stem.lower():
                return path
    return None


def _first(root: Path, names: tuple[str, ...]) -> Path | None:
    for base in ("", *SCAN_DIRS, *(f"{d}/public" for d in ("web", "app"))):
        for name in names:
            candidate = root / base / name
            if candidate.is_file():
                return candidate
    for sub in sorted((root / "web").glob("*/public")) if (root / "web").is_dir() else []:
        for name in names:
            if (sub / name).is_file():
                return sub / name
    return None


def _manifest(root: Path) -> dict[str, str]:
    path = _first(root, ("manifest.json", "site.webmanifest", "manifest.webmanifest"))
    if path is None:
        return {}
    try:
        raw: object = json.loads(path.read_text(encoding="utf-8"))
    except OSError, ValueError:
        return {}
    if not isinstance(raw, dict):
        return {}
    data = cast("dict[str, object]", raw)
    return {k: v for k, v in data.items() if isinstance(v, str)}


def _html_hints(root: Path) -> tuple[str | None, str | None]:
    path = _first(root, ("index.html",))
    if path is None:
        return None, None
    text = path.read_text(encoding="utf-8", errors="replace")
    title = _TITLE.search(text)
    theme = _THEME.search(text)
    return (title.group(1).strip() if title else None, theme.group(1) if theme else None)


def _full(colour: str) -> str:
    value = colour.upper()
    if len(value) == 4:
        value = "#" + "".join(c * 2 for c in value[1:])
    return value


def lighten(colour: str, amount: float = 0.6) -> str:
    """Mix a colour towards white: a dark-mode counterpart that stays recognisable."""
    value = _full(colour)
    channels = [int(value[i : i + 2], 16) for i in (1, 3, 5)]
    mixed = [round(c + (255 - c) * amount) for c in channels]
    return "#" + "".join(f"{c:02X}" for c in mixed)


def darken(colour: str, amount: float = 0.85) -> str:
    value = _full(colour)
    channels = [int(value[i : i + 2], 16) for i in (1, 3, 5)]
    return "#" + "".join(f"{round(c * (1 - amount)):02X}" for c in channels)


def _dominant(svg: str) -> str | None:
    counts: dict[str, int] = {}
    for match in _HEX.findall(svg):
        key = _full(match)
        if key.lower() not in _NEUTRAL:
            counts[key] = counts.get(key, 0) + 1
    return max(counts, key=lambda k: counts[k]) if counts else None


def _slots(files: list[Path]) -> dict[str, Path]:
    slots: dict[str, Path] = {}
    for slot, words in SLOT_NAMES.items():
        picked = _pick(files, words)
        if picked is not None:
            slots[slot] = picked
    if "mark" not in slots and files:
        slots["mark"] = files[0]
    return slots


def bootstrap(source: Path, target: Path, *, force: bool = False) -> Guess:
    """Create `<target>/brand/` from the sample, then replace what `source` can tell us."""
    guess = Guess()
    guess.written = init_kit(target, force=force)
    kit = target / KIT_DIR
    files = _candidates(source)
    slots = _slots(files)
    texts: dict[str, str] = {}
    for slot, path in slots.items():
        text = path.read_text(encoding="utf-8")
        dest = kit / "masters" / f"{slot}.svg"
        dest.write_text(text, encoding="utf-8")
        texts[slot] = text
        guess.notes.append(f"{slot}: {path.relative_to(source)} copied to masters/{slot}.svg")
    for slot in ("small-mark", "mark", "maskable", "circle-safe"):
        if slot not in slots:
            guess.notes.append(f"{slot}: nothing found, the sample master stays (replace masters/{slot}.svg)")
    manifest = _manifest(source)
    title, theme_meta = _html_hints(source)
    name = manifest.get("name") or manifest.get("short_name") or title
    primary = manifest.get("theme_color") or theme_meta
    source_of_primary = "manifest theme_color" if manifest.get("theme_color") else "index.html theme-color"
    if not primary:
        primary = _dominant(texts.get("mark", ""))
        source_of_primary = "dominant colour of the logo SVG"
    paper = manifest.get("background_color")
    brand = kit / BRAND_FILE
    text = brand.read_text(encoding="utf-8")
    if name:
        text = text.replace("Example Co", name).replace(
            "\u041f\u0440\u0438\u043a\u043b\u0430\u0434 \u041a\u043e", name
        )
        guess.notes.append(f"name: {name!r} (replace the uk text if it differs)")
    else:
        guess.notes.append("name: not found, the sample name stays")
    if primary and _HEX.fullmatch(primary):
        text = text.replace(SAMPLE_PRIMARY[0], _full(primary)).replace(SAMPLE_PRIMARY[1], lighten(primary))
        for slot in {"maskable", "circle-safe", "small-mark", "mark", "still", "animated"} - set(slots):
            sample = kit / "masters" / f"{slot}.svg"
            sample.write_text(
                sample.read_text(encoding="utf-8").replace(SAMPLE_PRIMARY[0], _full(primary)),
                encoding="utf-8",
            )
        guess.notes.append(
            f"primary: {_full(primary)} from {source_of_primary}; dark {lighten(primary)} derived"
        )
    else:
        guess.notes.append("primary: not found, the sample colour stays")
    if paper and _HEX.fullmatch(paper):
        text = text.replace(SAMPLE_PAPER[0], _full(paper), 1).replace(SAMPLE_PAPER[1], darken(paper, 0.9), 1)
        guess.notes.append(f"paper: {_full(paper)} from manifest background_color; dark derived")
    else:
        guess.notes.append("paper: not found, the sample paper stays")
    brand.write_text(text, encoding="utf-8")
    guess.notes.append(
        "fonts, pairs, mission and vision are the sample's: review them, then `brandforge check`"
    )
    return guess
