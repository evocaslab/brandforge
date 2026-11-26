"""`brandkit init`: copy the sample kit (brand.yaml and master SVG slots) into `<dir>/brand/`."""

from importlib import resources
from importlib.resources.abc import Traversable
from pathlib import Path

from .config import BRAND_FILE, KIT_DIR


class ScaffoldError(Exception):
    """The target already holds a kit."""


def _copy(source: Traversable, target: Path, written: list[Path]) -> None:
    if source.is_dir():
        for child in sorted(source.iterdir(), key=lambda item: item.name):
            _copy(child, target / child.name, written)
        return
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(source.read_bytes())
    written.append(target)


def init_kit(directory: Path, *, force: bool = False) -> list[Path]:
    """Create `<directory>/brand/` from the sample; refuses to overwrite an existing brand.yaml without `force`."""
    kit = directory / KIT_DIR
    if (kit / BRAND_FILE).exists() and not force:
        msg = f"{kit / BRAND_FILE} already exists (use --force to overwrite the sample files)"
        raise ScaffoldError(msg)
    written: list[Path] = []
    _copy(resources.files("evocaslab_brandkit") / "templates" / "init", kit, written)
    return written
