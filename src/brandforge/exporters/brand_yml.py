"""brand.yml (Posit): `generated/_brand.yml`, the brand file Quarto and Shiny read. Opt-in (`exports: [brand-yml]`).

Mapping (every path is relative to `generated/`, where the file lives; a key the kit cannot fill is left out):

- `meta.name`: the brand name in the default language. brand.yaml has no web address, so no `meta.link`.
- `logo`: `images` (one entry per file used, `alt` = the brand name) and `small` / `medium` / `large` naming them.
  The files are picked with the asset resolver (`assets.resolve`, still files only): small = the small mark (else the
  mark), medium = the mark, large = the lockup (else the mark). A size with a dark file gets `{light, dark}`.
- `color.palette`: every role's light value, under the role name. The theme colours name a palette entry
  (`foreground: ink`): foreground <- ink, background <- paper, primary, secondary <- muted, tertiary <- surface-sunken
  or surface, success, info, warning, danger, link <- primary-text (first role found). brand.yml has one colour set,
  so the dark values are not exported. A theme colour whose role is named like a theme key gets the hex value, so no
  name is both a palette entry and a theme colour reference (brand_yml resolves theme keys over palette names).
- `typography.fonts`: one `source: file` entry per family with self-hosted files (path, weight, style). `base`,
  `headings` and `monospace` name the family of the font role for body text, headings and code.
"""

import posixpath

import yaml

from brandforge.assets import Resolution, records, resolve
from brandforge.config import GENERATED_DIR, Brand, Font, FontFile
from brandforge.svgtools import normalise_hex
from brandforge.tokens import HEADER

NAME = "brand-yml"
SPEC = "brand.yml (Posit)"
SPEC_VERSION = "Quarto 1.6.37 schema"
URL = "https://posit-dev.github.io/brand-yml/"
NOTE = (
    "Quarto and Shiny brand file: name, logos (light and dark), colour palette and theme, self-hosted fonts."
)
OUTPUT = f"{GENERATED_DIR}/_brand.yml"

# brand.yml logo size -> (form asked of the resolver, display size in px).
LOGO_SIZES: tuple[tuple[str, str, int], ...] = (
    ("small", "small-mark", 16),
    ("medium", "mark", 64),
    ("large", "lockup", 512),
)
# brand.yml theme colour -> brandforge roles, first found wins.
THEME_ROLES: tuple[tuple[str, tuple[str, ...]], ...] = (
    ("foreground", ("ink", "text", "foreground")),
    ("background", ("paper", "background")),
    ("primary", ("primary",)),
    ("secondary", ("muted", "secondary")),
    ("tertiary", ("surface-sunken", "surface", "tertiary")),
    ("success", ("success",)),
    ("info", ("info",)),
    ("warning", ("warning",)),
    ("danger", ("danger", "error")),
    ("link", ("primary-text", "link")),
)
# brand.yml typography slot -> brandforge font role keys, first found wins.
FONT_SLOTS: tuple[tuple[str, tuple[str, ...]], ...] = (
    ("base", ("body", "sans", "text", "base")),
    ("headings", ("display", "heading", "headings")),
    ("monospace", ("mono", "code", "monospace")),
)
_WEIGHTS = frozenset(range(100, 1000, 100))


def _rel(path: str) -> str:
    """A kit-relative path as seen from `generated/`."""
    return posixpath.relpath(path, GENERATED_DIR)


def _meta(brand: Brand) -> dict[str, object]:
    return {"name": brand.name[brand.default_language]}


def _logo(brand: Brand) -> dict[str, object]:
    items = records(brand)
    alt = brand.name[brand.default_language]
    images: dict[str, object] = {}
    sizes: dict[str, object] = {}

    def image(found: Resolution) -> str:
        images.setdefault(found.record.id, {"path": _rel(found.record.path), "alt": alt})
        return found.record.id

    for size, form, px in LOGO_SIZES:
        light = resolve(items, form, px, "light", reduced_motion=True)
        dark = resolve(items, form, px, "dark", reduced_motion=True)
        if light is None or dark is None:
            continue
        if light.record.id == dark.record.id:
            sizes[size] = image(light)
        else:
            sizes[size] = {"light": image(light), "dark": image(dark)}
    return {"images": images, **sizes} if sizes else {}


def _color(brand: Brand) -> dict[str, object]:
    palette = {name: normalise_hex(role.light) for name, role in brand.roles.items()}
    theme_keys = {key for key, _ in THEME_ROLES}
    theme: dict[str, object] = {}
    for key, candidates in THEME_ROLES:
        role = next((name for name in candidates if name in brand.roles), None)
        if role is not None:
            theme[key] = palette[role] if role in theme_keys else role
    return {"palette": palette, **theme}


def _weight(file: FontFile) -> int | None:
    """The file's weight when brand.yml can say it (100..900 in steps of 100); a variable range is left out."""
    weight = int(file.weight) if isinstance(file.weight, int) or file.weight.isdigit() else None
    return weight if weight in _WEIGHTS else None


def _font_file(file: FontFile) -> dict[str, object]:
    entry: dict[str, object] = {"path": _rel(file.path)}
    weight = _weight(file)
    if weight is not None:
        entry["weight"] = weight
    entry["style"] = file.style
    return entry


def _font_role(brand: Brand, keys: tuple[str, ...]) -> Font | None:
    return next((brand.fonts[key] for key in keys if key in brand.fonts), None)


def _typography(brand: Brand) -> dict[str, object]:
    files: dict[str, list[dict[str, object]]] = {}
    for font in brand.fonts.values():
        if font.files:
            have = files.setdefault(font.family, [])
            have.extend(entry for entry in map(_font_file, font.files) if entry not in have)
    out: dict[str, object] = {}
    if files:
        out["fonts"] = [
            {"family": family, "source": "file", "files": entries} for family, entries in files.items()
        ]
    for slot, keys in FONT_SLOTS:
        font = _font_role(brand, keys)
        if font is not None:
            out[slot] = {"family": font.family}
    return out


def document(brand: Brand) -> dict[str, object]:
    """The brand.yml document as a mapping in output order; sections with nothing to say are left out."""
    sections = {
        "meta": _meta(brand),
        "logo": _logo(brand),
        "color": _color(brand),
        "typography": _typography(brand),
    }
    return {key: value for key, value in sections.items() if value}


def render(brand: Brand) -> dict[str, str]:
    body = yaml.safe_dump(document(brand), sort_keys=False, allow_unicode=True, width=1000)
    return {OUTPUT: f"# {HEADER} Format: brand.yml ({SPEC_VERSION}).\n{body}"}
