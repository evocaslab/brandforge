"""`brandforge build`: tokens, SVG variants, favicon, and PNG/ICO exports into `<kit>/generated/`.

The build is a pure plan (`plan`) plus a writer that touches only files whose bytes changed, so a second run
changes nothing. PNGs need `resvg` on PATH (or `BRANDFORGE_RESVG`); without it they are skipped with a message.
"""

import hashlib
import json
import os
import shutil
import struct
import subprocess
import sys
import tempfile
from collections.abc import Callable
from dataclasses import dataclass, field
from pathlib import Path

from . import __version__, animation, banner, exporters, extension, lockup, svgtools, terminal
from .assets import favicon_source, records
from .config import GENERATED_DIR, PREVIEW_FILE, Asset, Brand
from .legal import REUSE_FILE, reuse_snippet
from .tokens import tokens_css

RESVG_ENV = "BRANDFORGE_RESVG"
LEGACY_RESVG_ENV = "BRANDKIT_RESVG"  # deprecated alias, read for one release (0.3.x) with a warning
ICON_SCALE = 0.7  # the mark fills about 70 % of an opaque app icon (branding practice)


class BuildError(Exception):
    """A master is missing or unreadable, or resvg failed."""


@dataclass(frozen=True)
class RasterJob:
    path: str  # relative to the kit
    svg: str
    width: int
    height: int


@dataclass(frozen=True)
class Plan:
    texts: dict[str, str]  # relative path -> content
    rasters: tuple[RasterJob, ...]
    ico: dict[str, tuple[str, ...]] = field(default_factory=dict)  # ico path -> PNG paths it embeds


@dataclass
class BuildReport:
    written: list[str] = field(default_factory=list)
    unchanged: list[str] = field(default_factory=list)
    removed: list[str] = field(default_factory=list)
    stale: list[str] = field(default_factory=list)
    png_skipped: str | None = None
    upgraded_from: str | None = None  # set when another brandforge version built the previous output
    new: list[str] = field(default_factory=list)  # after an upgrade: files the previous build did not make


def _listed_files(manifest: Path) -> tuple[str, set[str]] | None:
    """(brandforge version, generated paths) of the previous build; None when there is no readable manifest.

    A manifest without `version` was written by a brandforge that did not record it.
    """
    try:
        data = json.loads(manifest.read_text(encoding="utf-8"))
        paths = {entry["path"] for part in ("files", "rasters") for entry in data[part]}
    except OSError, ValueError, KeyError, TypeError:
        return None
    return str(data.get("version", "an earlier version")), paths


def _colour(brand: Brand, token: str, theme: str) -> str:
    role = brand.roles.get(token)
    return svgtools.normalise_hex(role.value(theme) if role is not None else token)


def dark_mapping(brand: Brand, asset: Asset | None = None) -> dict[str, str]:
    """Light colour -> dark colour.

    The role map (first role wins on a shared light value), then the brand's `colour_map`, then the asset's own
    `colour_map`. Map keys and values are hex colours or role names.
    """
    mapping: dict[str, str] = {}
    for role in brand.roles.values():
        mapping.setdefault(svgtools.normalise_hex(role.light), svgtools.normalise_hex(role.dark))
    overrides = [brand.colour_map] + ([asset.colour_map] if asset is not None else [])
    for table in overrides:
        for light, dark in table.items():
            mapping[_colour(brand, light, "light")] = _colour(brand, dark, "dark")
    return mapping


def dark_version(kit: Path, brand: Brand, asset: Asset, light_text: str) -> str:
    """The dark SVG of an asset: its own dark master when it lists one, else the light text remapped."""
    if asset.dark_path is not None:
        return svgtools.recolour(lockup.drawn(kit, brand, asset, read_master(kit, asset.dark_path)), {})
    return svgtools.recolour(light_text, dark_mapping(brand, asset))


def read_master(kit: Path, rel: str) -> str:
    try:
        return (kit / rel).read_text(encoding="utf-8")
    except OSError as exc:
        msg = f"cannot read master {rel}: {exc.strerror}"
        raise BuildError(msg) from exc


def animated_masters(brand: Brand, masters: dict[str, str]) -> dict[str, str]:
    """Asset id -> animated SVG text, for the assets that declare an `animation`."""
    return {
        asset.id: animation.render(masters[asset.id], asset.animation)
        for asset in brand.assets
        if asset.animation is not None
    }


CSS_FILE = f"{GENERATED_DIR}/tokens.css"
MANIFEST_FILE = f"{GENERATED_DIR}/manifest.json"


def _with_exports(
    brand: Brand, texts: dict[str, str], rasters: list[RasterJob], ico: dict[str, tuple[str, ...]]
) -> dict[str, str]:
    """`texts` with the export formats' files (tokens.json and the `exports:` ones) after tokens.css.

    A path an exporter shares with another output is an error, as is anything `exporters` refuses.
    """
    try:
        exported = exporters.render_selected(brand)
    except exporters.ExportError as exc:
        raise BuildError(str(exc)) from exc
    taken = set(texts) | {job.path for job in rasters} | set(ico) | {MANIFEST_FILE}
    if clash := sorted(taken & set(exported)):
        msg = f"an export format writes a path another output writes: {', '.join(clash)}"
        raise BuildError(msg)
    rest = {path: text for path, text in texts.items() if path != CSS_FILE}
    return {CSS_FILE: texts[CSS_FILE], **exported, **rest}


def plan(kit: Path, brand: Brand) -> Plan:
    texts: dict[str, str] = {CSS_FILE: tokens_css(brand)}
    reuse = reuse_snippet(brand)
    if reuse is not None:
        texts[REUSE_FILE] = reuse
    masters = {
        asset.id: lockup.drawn(kit, brand, asset, read_master(kit, asset.path)) for asset in brand.assets
    }
    animated = animated_masters(brand, masters)
    if animated:
        replay = {a.id: list(a.animation.replay) for a in brand.assets if a.animation is not None}
        texts[f"{GENERATED_DIR}/{animation.LOADER_FILE}"] = animation.loader(replay)
    for record in records(brand):
        if not record.generated or record.id == "favicon":
            continue
        if record.id in animated:
            texts[record.path] = animated[record.id]
            continue
        whole = brand.asset_by_id(record.id)
        if whole is not None and whole.outlined:
            texts[record.path] = masters[record.id]
            continue
        base_id = record.id.rsplit("-", 1)[0]
        source = animated.get(base_id, masters[base_id])
        if record.theme == "dark":
            owner = brand.asset_by_id(base_id)
            if owner is not None and owner.dark_path is not None:
                dark_source = lockup.drawn(kit, brand, owner, read_master(kit, owner.dark_path))
                dark_source = (
                    animation.render(dark_source, owner.animation) if owner.animation else dark_source
                )
                texts[record.path] = svgtools.recolour(dark_source, {})
            else:
                texts[record.path] = svgtools.recolour(source, dark_mapping(brand, owner))
        else:
            texts[record.path] = svgtools.to_mono(svgtools.recolour(source, {}))
    favicon_id = favicon_source(brand)
    if favicon_id is not None and not any(asset.form == "favicon" for asset in brand.assets):
        fav = brand.asset_by_id(favicon_id)
        texts[f"{GENERATED_DIR}/favicon.svg"] = svgtools.with_dark_style(
            masters[favicon_id], dark_mapping(brand, fav)
        )

    rasters, ico = _raster_plan(brand, masters, favicon_id)
    rasters += _extension_and_banners(kit, brand, masters, texts)
    texts[terminal.TERMINAL_FILE] = terminal.palette_json(brand)
    texts = _with_exports(brand, texts, rasters, ico)
    manifest = {
        "generator": "brandforge",
        "version": __version__,
        "files": [
            {
                "path": path,
                "bytes": len(text.encode()),
                "sha256": hashlib.sha256(text.encode()).hexdigest(),
            }
            for path, text in sorted(texts.items())
        ],
        "rasters": [{"path": job.path, "width": job.width, "height": job.height} for job in rasters]
        + [{"path": path, "embeds": list(parts)} for path, parts in ico.items()],
    }
    texts[MANIFEST_FILE] = json.dumps(manifest, indent=2) + "\n"
    return Plan(texts, tuple(rasters), ico)


def _extension_and_banners(
    kit: Path, brand: Brand, masters: dict[str, str], texts: dict[str, str]
) -> list[RasterJob]:
    """Add the extension fragment and the banner texts to `texts`; return the extension icons and social cards."""
    rasters = [RasterJob(job.path, job.svg, job.size, job.size) for job in extension.jobs(brand, masters)]
    ext_fragment = extension.fragment(brand)
    if ext_fragment is not None:
        texts[extension.FRAGMENT_FILE] = ext_fragment
    banners = _banners(kit, brand, masters)
    if banners is not None:
        texts.update(banners.texts)
        rasters += [RasterJob(card.path, card.svg, card.width, card.height) for card in banners.cards]
    return rasters


def _banners(kit: Path, brand: Brand, masters: dict[str, str]) -> banner.Banners | None:
    """The README banners and social cards from the first `mark` master (dark colours for the dark banner)."""
    mark = next((asset for asset in brand.assets if asset.form == "mark"), None)
    if mark is None:
        return banner.render(kit, brand, None, None)
    light = svgtools.recolour(masters[mark.id], {})
    return banner.render(kit, brand, light, dark_version(kit, brand, mark, masters[mark.id]))


def _raster_plan(
    brand: Brand,
    masters: dict[str, str],
    favicon_id: str | None,
) -> tuple[list[RasterJob], dict[str, tuple[str, ...]]]:
    rasters: list[RasterJob] = []
    ico: dict[str, tuple[str, ...]] = {}
    by_form: dict[str, str] = {}
    for asset in brand.assets:
        by_form.setdefault(asset.form, asset.id)
    background = brand.roles[brand.icons.background_role].light.upper()
    png = f"{GENERATED_DIR}/png"

    def square(source: str, path: str, size: int, *, opaque: bool, scale: float = ICON_SCALE) -> None:
        text = svgtools.compose_on_background(source, background, scale) if opaque else source
        rasters.append(RasterJob(path, text, size, size))

    if favicon_id is not None:
        for size in (16, 32, 48):
            square(masters[favicon_id], f"{png}/favicon-{size}.png", size, opaque=False)
        ico[f"{GENERATED_DIR}/favicon.ico"] = tuple(f"{png}/favicon-{size}.png" for size in (16, 32, 48))
    mark = by_form.get("mark")
    if mark is not None:
        square(masters[mark], f"{png}/apple-touch-icon.png", 180, opaque=True)
        square(masters[mark], f"{png}/icon-192.png", 192, opaque=False)
        square(masters[mark], f"{png}/icon-512.png", 512, opaque=False)
    if "maskable" in by_form:
        square(masters[by_form["maskable"]], f"{png}/icon-maskable-512.png", 512, opaque=False)
    avatar = by_form.get("circle-safe") or mark
    if avatar is not None:
        for size in (400, 1024):
            square(masters[avatar], f"{png}/avatar-{size}.png", size, opaque=True, scale=1.0)
    return rasters, ico


# region PNG and ICO


def find_resvg() -> str | None:
    override = os.environ.get(RESVG_ENV)
    if override:
        return override
    legacy = os.environ.get(LEGACY_RESVG_ENV)
    if legacy:
        sys.stderr.write(f"brandforge: {LEGACY_RESVG_ENV} is deprecated, set {RESVG_ENV} instead\n")
        return legacy
    found = shutil.which("resvg")
    if found:
        return found
    cargo = Path.home() / ".cargo" / "bin" / "resvg"
    return str(cargo) if cargo.is_file() else None


def render_png(resvg: str, job: RasterJob) -> bytes:
    """Render one job with `resvg --width W --height H in.svg out.png`."""
    with tempfile.TemporaryDirectory(prefix="brandforge-") as tmp:
        source = Path(tmp) / "in.svg"
        target = Path(tmp) / "out.png"
        source.write_text(job.svg, encoding="utf-8")
        command = [resvg, "--width", str(job.width), "--height", str(job.height), str(source), str(target)]
        try:
            done = subprocess.run(command, capture_output=True, text=True, check=False, timeout=60)  # noqa: S603
        except (OSError, subprocess.TimeoutExpired) as exc:
            msg = f"resvg failed for {job.path}: {exc}"
            raise BuildError(msg) from exc
        if done.returncode != 0 or not target.is_file():
            msg = f"resvg failed for {job.path}: {done.stderr.strip() or 'exit ' + str(done.returncode)}"
            raise BuildError(msg)
        return target.read_bytes()


def png_size(data: bytes) -> tuple[int, int]:
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        msg = "not a PNG"
        raise BuildError(msg)
    width, height = struct.unpack(">II", data[16:24])
    return width, height


def make_ico(images: list[bytes]) -> bytes:
    """An .ico holding PNG images (supported since Windows Vista and by every browser)."""
    header = struct.pack("<HHH", 0, 1, len(images))
    offset = 6 + 16 * len(images)
    entries = b""
    for data in images:
        width, height = png_size(data)
        entries += struct.pack(
            "<BBBBHHII",
            0 if width >= 256 else width,
            0 if height >= 256 else height,
            0,
            0,
            1,
            32,
            len(data),
            offset,
        )
        offset += len(data)
    return header + entries + b"".join(images)


# endregion


def _write_if_changed(path: Path, data: bytes, report: BuildReport, rel: str, *, dry: bool) -> None:
    if path.is_file() and path.read_bytes() == data:
        report.unchanged.append(rel)
        return
    if dry:
        report.stale.append(rel)
        return
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    report.written.append(rel)


def build(
    kit: Path,
    brand: Brand,
    *,
    dry: bool = False,
    resvg_finder: Callable[[], str | None] = find_resvg,
) -> BuildReport:
    """Write every generated file; with `dry`, only list the files that would change (`stale`)."""
    report = BuildReport()
    the_plan = plan(kit, brand)
    previous = _listed_files(kit / MANIFEST_FILE)  # before it is overwritten
    for rel, text in the_plan.texts.items():
        _write_if_changed(kit / rel, text.encode(), report, rel, dry=dry)
    wanted = set(the_plan.texts) | {job.path for job in the_plan.rasters} | set(the_plan.ico)

    resvg = resvg_finder()
    if resvg is None:
        report.png_skipped = (
            f"resvg not found on PATH (set {RESVG_ENV} or install it: https://github.com/linebender/resvg); "
            "PNG and ICO files were not built"
        )
    else:
        pngs: dict[str, bytes] = {}
        for job in the_plan.rasters:
            pngs[job.path] = render_png(resvg, job)
            _write_if_changed(kit / job.path, pngs[job.path], report, job.path, dry=dry)
        for ico_path, parts in the_plan.ico.items():
            _write_if_changed(
                kit / ico_path, make_ico([pngs[part] for part in parts]), report, ico_path, dry=dry
            )

    root = kit / GENERATED_DIR
    if root.is_dir():
        for found in sorted(root.rglob("*")):
            rel = found.relative_to(kit).as_posix()
            if found.is_file() and rel not in wanted and found.name != PREVIEW_FILE:
                if dry:
                    report.stale.append(rel)
                else:
                    found.unlink()
                    report.removed.append(rel)
    if previous is not None and previous[0] != __version__:
        report.upgraded_from, before = previous
        # Without resvg the PNG and ICO files are not there, so they are not reported.
        report.new = sorted(rel for rel in wanted - before - {MANIFEST_FILE} if dry or (kit / rel).is_file())
    return report
