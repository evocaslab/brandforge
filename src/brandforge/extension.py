"""Browser extension (Manifest V3) icons: the store and toolbar sizes, action states, and a manifest fragment.

Every icon draws the mark on a rounded plate in the app-icon background colour (`icons.background_role`), so a
mark that is too dark for a dark toolbar (or too light for a light one) still has an edge that stands out. The 128 px
icon keeps the store's 16 px transparent padding (96 px art). Toolbar sizes use the small mark when the kit has one.

Output, under `generated/extension/`:

- `icon-{16,32,48,128}.png`, `action-{16,24,32}.png` (the mark in the brand colour) and `action-off-{16,24,32}.png`
  (grey: not connected, or a page the extension does not serve);
- `wxt/icon/` with the same files in WXT's `public/icon/` layout (`16.png` ... `128.png`, `action-*.png`);
- `extension-icons.json`: the `icons` and `action.default_icon` blocks to merge into `manifest.json`, with paths
  for that `icon/` folder.
"""

import json
from dataclasses import dataclass
from pathlib import Path

from . import svgtools
from .config import GENERATED_DIR, Brand, Theme
from .contrast import THRESHOLDS, ContrastRow, ratio

EXT_DIR = f"{GENERATED_DIR}/extension"
FRAGMENT_FILE = f"{EXT_DIR}/extension-icons.json"
ICON_SIZES = (16, 32, 48, 128)
ACTION_SIZES = (16, 24, 32)
STORE_SIZE = 128
STORE_PADDING = 16  # Chrome Web Store: 96 px art inside 16 px of transparent padding
PLATE_RADIUS = 0.22  # corner radius as a fraction of the plate side
MARK_SCALE = 0.78  # the mark's share of the plate side
OFF_COLOUR = "#808080"  # the grey "inactive" action: 3.9:1 on a white plate; the plate carries the dark toolbar
BRAND_ROLE = "primary"  # the action icon's colour when the kit has this role
# Assumed toolbar backgrounds: Chrome's light toolbar and the lightest common dark one (Chrome, Firefox, Edge).
TOOLBARS: dict[Theme, str] = {"light": "#FFFFFF", "dark": "#3C3C3C"}
SMALL_LIMIT = 32  # sizes up to this use the small mark when there is one


@dataclass(frozen=True)
class IconJob:
    path: str  # relative to the kit
    svg: str
    size: int


def _sources(brand: Brand) -> tuple[str, str] | None:
    """Asset ids of the large and the small source mark, or None when the kit has no mark."""
    by_form: dict[str, str] = {}
    for asset in brand.assets:
        by_form.setdefault(asset.form, asset.id)
    mark = by_form.get("mark")
    if mark is None:
        return None
    return mark, by_form.get("small-mark", mark)


def _plate_colour(brand: Brand) -> str:
    return brand.roles[brand.icons.background_role].light.upper()


def action_colour(brand: Brand, master: str) -> str:
    """The brand colour of the action icon: the `primary` role, else the master's first colour."""
    role = brand.roles.get(BRAND_ROLE)
    if role is not None:
        return svgtools.normalise_hex(role.light)
    found = sorted(svgtools.used_colours(svgtools.recolour(master, {})))
    return found[0] if found else OFF_COLOUR


def on_plate(text: str, plate: str, size: int) -> str:
    """The master centred on a rounded plate; the store size keeps its transparent padding."""
    inner, vb = svgtools.inner_and_box(text)
    pad = STORE_PADDING if size >= STORE_SIZE else 0
    side = size - 2 * pad
    art = side * MARK_SCALE
    offset = (size - art) / 2
    radius = side * PLATE_RADIUS
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size} {size}" width="{size}" height="{size}">'
        f'<rect x="{pad}" y="{pad}" width="{side}" height="{side}" rx="{radius:g}" fill="{plate}"/>'
        f'<svg x="{offset:g}" y="{offset:g}" width="{art:g}" height="{art:g}" viewBox="{vb}">{inner}</svg>'
        "</svg>"
    )


def _solid(text: str, colour: str) -> str:
    """Every painted colour of the master becomes `colour`."""
    return svgtools.to_mono(text).replace("currentColor", colour)


def wxt_name(name: str) -> str:
    """WXT's `public/icon/` name of an output file: `icon-16.png` is `16.png`, action files keep their name."""
    return name.removeprefix("icon-")


def jobs(brand: Brand, masters: dict[str, str]) -> list[IconJob]:
    """Every extension PNG, flat and in the WXT layout; empty when the kit has no mark."""
    sources = _sources(brand)
    if sources is None:
        return []
    large, small = (masters[asset_id] for asset_id in sources)
    plate = _plate_colour(brand)
    brand_colour = action_colour(brand, small)
    files: list[tuple[str, str, int]] = []
    for size in ICON_SIZES:
        source = small if size <= SMALL_LIMIT else large
        files.append((f"icon-{size}.png", on_plate(svgtools.recolour(source, {}), plate, size), size))
    for size in ACTION_SIZES:
        files.append((f"action-{size}.png", on_plate(_solid(small, brand_colour), plate, size), size))
    for size in ACTION_SIZES:
        files.append((f"action-off-{size}.png", on_plate(_solid(small, OFF_COLOUR), plate, size), size))
    out = [IconJob(f"{EXT_DIR}/{name}", svg, size) for name, svg, size in files]
    out += [IconJob(f"{EXT_DIR}/wxt/icon/{wxt_name(name)}", svg, size) for name, svg, size in files]
    return out


def fragment(brand: Brand) -> str | None:
    """The MV3 `icons` and `action` blocks (paths in WXT's `icon/` folder); None when the kit has no mark."""
    if _sources(brand) is None:
        return None
    document = {
        "icons": {str(size): f"icon/{size}.png" for size in ICON_SIZES},
        "action": {"default_icon": {str(size): f"icon/action-{size}.png" for size in ACTION_SIZES}},
    }
    return json.dumps(document, indent=2) + "\n"


def toolbar_rows(kit: Path, brand: Brand) -> list[ContrastRow]:
    """Contrast of the 16 px icon and action icon on the light and dark toolbars.

    A toolbar icon is a UI component (WCAG 1.4.11, 3:1): it passes when at least one of its colours (the plate or
    the mark) reaches 3:1 against the toolbar. Empty when the kit has no mark or the small master is unreadable.
    """
    sources = _sources(brand)
    asset = brand.asset_by_id(sources[1]) if sources is not None else None
    if asset is None:
        return []
    try:
        small = svgtools.recolour((kit / asset.path).read_text(encoding="utf-8"), {})
    except OSError:
        return []
    plate = _plate_colour(brand)
    icons = {
        "extension icon-16": {plate} | svgtools.used_colours(small),
        "extension action-16": {plate, action_colour(brand, small)},
    }
    required = THRESHOLDS["ui", "aa"]
    rows: list[ContrastRow] = []
    for name, colours in icons.items():
        for theme, toolbar in TOOLBARS.items():
            best = max(sorted(colours), key=lambda colour, bg=toolbar: ratio(colour, bg))
            value = ratio(best, toolbar)
            rows.append(
                ContrastRow(
                    theme=theme,
                    fg=name,
                    bg=f"{theme} toolbar",
                    fg_hex=best.upper(),
                    bg_hex=toolbar,
                    kind="ui",
                    level="aa",
                    ratio=value,
                    required=required,
                    passes_declared=value >= required,
                    passes_aa=value >= required,
                    passes_aaa=value >= THRESHOLDS["ui", "aaa"],
                    use="Browser extension toolbar icon (best of plate and mark colours)",
                )
            )
    return rows
