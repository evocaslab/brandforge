"""The asset list of a kit (masters and the files `build` derives from them) and the fallback resolver."""

from dataclasses import dataclass
from typing import Literal

from .config import GENERATED_DIR, Brand

type RecordTheme = Literal["light", "dark", "any"]

# At or below this size (px) a mark prefers the small mark (fewer, thicker parts) when the kit has one.
SMALL_MAX_PX = 24

FORM_ALIASES: dict[str, str] = {"avatar": "circle-safe"}

# The forms tried for a requested form, first match wins. The animated mark falls back to the still, then to the mark.
FALLBACKS: dict[str, tuple[str, ...]] = {
    "mark": ("mark",),
    "small-mark": ("small-mark", "mark"),
    "circle-safe": ("circle-safe", "mark"),
    "still": ("still", "mark"),
    "animated": ("animated", "still", "mark"),
    "maskable": ("maskable",),
    "mono": ("mono",),
    "favicon": ("favicon", "small-mark", "mark"),
    "lockup": ("lockup", "mark"),
}
SMALL_FORMS = frozenset({"mark", "still", "lockup"})


@dataclass(frozen=True)
class AssetRecord:
    id: str
    form: str
    theme: RecordTheme
    path: str  # relative to the kit directory
    generated: bool
    animated: bool = False
    base: str = ""  # form of the master a derived file comes from


def records(brand: Brand) -> list[AssetRecord]:
    """Masters as declared plus the variants `build` writes for them, in a stable order."""
    out: list[AssetRecord] = []
    has_favicon = any(asset.form == "favicon" for asset in brand.assets)
    for asset in brand.assets:
        out.append(
            AssetRecord(
                asset.id,
                asset.form,
                "any",
                asset.built_path,
                generated=asset.animation is not None or asset.outlined,
                animated=asset.is_animated,
            )
        )
        if asset.dark and asset.form != "mono":
            out.append(
                AssetRecord(
                    f"{asset.id}-dark",
                    asset.form,
                    "dark",
                    f"{GENERATED_DIR}/{asset.id}-dark.svg",
                    generated=True,
                    animated=asset.is_animated,
                ),
            )
        if asset.make_mono and asset.form != "mono":
            out.append(
                AssetRecord(
                    f"{asset.id}-mono",
                    "mono",
                    "any",
                    f"{GENERATED_DIR}/{asset.id}-mono.svg",
                    generated=True,
                    base=asset.form,
                ),
            )
    if not has_favicon and favicon_source(brand) is not None:
        out.append(AssetRecord("favicon", "favicon", "any", f"{GENERATED_DIR}/favicon.svg", generated=True))
    return out


def favicon_source(brand: Brand) -> str | None:
    """Id of the master the favicon is cut from: the small mark, else the mark."""
    for form in ("small-mark", "mark"):
        for asset in brand.assets:
            if asset.form == form:
                return asset.id
    return None


@dataclass(frozen=True)
class Resolution:
    record: AssetRecord
    form: str  # the form that matched, which may differ from the one asked for


def resolve(
    items: list[AssetRecord],
    form: str,
    size: int,
    theme: str,
    *,
    reduced_motion: bool = False,
) -> Resolution | None:
    """Pick the asset for a form, display size, page theme and motion preference; None when nothing fits.

    Order: the requested form's fallback chain (the animated form skips to the still under reduced motion; a mark
    at or below SMALL_MAX_PX tries the small mark first); within one form the asset made for the theme, then the
    theme-neutral one.
    """
    form = FORM_ALIASES.get(form, form)
    chain = list(FALLBACKS.get(form, (form,)))
    if reduced_motion:
        chain = [name for name in chain if name != "animated"]
    if size <= SMALL_MAX_PX and form in SMALL_FORMS:
        chain.insert(0, "small-mark")
    if form == "mono":
        # Mono files come from several masters: the small mark's at small sizes, otherwise the mark's.
        order = ["small-mark", "mark"] if size <= SMALL_MAX_PX else ["mark", "small-mark"]
        items = sorted(items, key=lambda item: order.index(item.base) if item.base in order else len(order))
    themes: tuple[str, ...] = (theme, "any") if theme in {"light", "dark"} else ("any",)
    for name in chain:
        for wanted in themes:
            for item in items:
                if item.form != name or item.theme != wanted:
                    continue
                if reduced_motion and item.animated:
                    continue
                return Resolution(item, name)
    return None
