"""`brandforge check`: validate brand.yaml, contrast, and every master asset. Pure: reads files, never writes."""

import json
from dataclasses import asdict, dataclass, field
from pathlib import Path
from typing import Literal

from . import animation, banner, booktext, lockup, svgtools
from .assets import records
from .build import BuildError, build, dark_mapping
from .config import GENERATED_DIR, Asset, Brand, ConfigError, Font, load_brand
from .contrast import ContrastRow, contrast_rows, luminance, ratio
from .cvd import cvd_rows
from .extension import toolbar_rows
from .fonts import WOFF2_MAGIC, is_ofl, locate, missing_chars, required_for
from .jsonout import JSON_SCHEMA_VERSION
from .legal import is_license_ref
from .terminal import terminal_rows
from .tokens import is_generic

type Severity = Literal["error", "warning"]

# Default safe-zone radius as a fraction of the viewBox width, by form. Maskable: platforms crop to a circle of
# 40 % (W3C Web App Manifest); circle-safe: an avatar crop to the inscribed circle.
SAFE_RADIUS: dict[str, float] = {"maskable": 0.4, "circle-safe": 0.5}
SQUARE_FORMS = frozenset({"mark", "small-mark", "circle-safe", "still", "animated", "maskable"})
SQUARE_TOLERANCE = 0.01
MID_LUMINANCE = 0.18  # relative luminance that splits dark colours from light ones
LOOK_RATIO = 3.0  # a smaller contrast between the two tile colours is only a shade change


@dataclass(frozen=True)
class Finding:
    code: str
    severity: Severity
    message: str
    where: str = ""


@dataclass
class Report:
    findings: list[Finding] = field(default_factory=list)
    contrast: list[ContrastRow] = field(default_factory=list)

    def add(self, code: str, severity: Severity, message: str, where: str = "") -> None:
        self.findings.append(Finding(code, severity, message, where))

    @property
    def errors(self) -> list[Finding]:
        return [f for f in self.findings if f.severity == "error"]

    @property
    def warnings(self) -> list[Finding]:
        return [f for f in self.findings if f.severity == "warning"]

    def exit_code(self, *, strict: bool = False) -> int:
        return 1 if self.errors or (strict and self.warnings) else 0

    def to_json(self, *, strict: bool = False) -> str:
        document = {
            "schema_version": JSON_SCHEMA_VERSION,
            "ok": self.exit_code(strict=strict) == 0,
            "errors": len(self.errors),
            "warnings": len(self.warnings),
            "findings": [asdict(f) for f in self.findings],
            "contrast": [asdict(row) for row in self.contrast],
        }
        return json.dumps(document, indent=2, ensure_ascii=False)


def run_check(kit: Path) -> Report:
    report = Report()
    try:
        brand = load_brand(kit)
    except ConfigError as exc:
        for problem in exc.problems:
            report.add("config-invalid", "error", problem, "brand.yaml")
        return report
    _check_contrast(kit, brand, report)
    _check_palette(brand, report)
    _check_cvd(brand, report)
    _check_fonts(kit, brand, report)
    for asset in brand.assets:
        _check_asset(kit, brand, asset, report)
    _check_generated(kit, brand, report)
    _check_book(kit, brand, report)
    _check_development(kit, brand, report)
    _check_legal(kit, brand, report)
    return report


def _check_legal(kit: Path, brand: Brand, report: Report) -> None:
    """Every master has an artwork licence (`legal:`), and a `LicenseRef-` licence ships its text in the kit."""
    legal = brand.legal
    if legal is None:
        report.add(
            "licence-missing",
            "warning",
            "no `legal:` block: the artwork has no owner or licence (add `legal: {owner, artwork_license}`; "
            "all rights reserved is `LicenseRef-All-Rights-Reserved`)",
            "brand.yaml",
        )
        return
    seen: set[tuple[str, str | None]] = set()
    for asset in brand.assets:
        licence, text_file = legal.licence_for(asset.id)
        if not is_license_ref(licence) or (licence, text_file) in seen:
            continue
        seen.add((licence, text_file))
        target = _inside(kit, text_file, brand.family_dirs) if text_file else None
        if target is None or not target.is_file():
            report.add(
                "licence-text-missing",
                "error",
                f"licence {licence} needs its text in the kit: set `license_file` to a file in the kit"
                + (f" ({text_file} not found)" if text_file else ""),
                f"legal.assets.{asset.id}" if asset.id in legal.assets else "legal",
            )


def _check_development(kit: Path, brand: Brand, report: Report) -> None:
    """Every variant file of `development:` exists inside the kit, is a safe SVG, and animates only with a guard."""
    if brand.development is None:
        return
    for item in brand.development.items:
        for variant in item.variants:
            if variant.path is None:
                continue
            where = f"development.items.{item.id}.variants.{variant.id}"
            target = _inside(kit, variant.path, brand.family_dirs)
            if target is None:
                report.add("dev-variant-path", "error", "variant path leaves the kit directory", where)
            elif not target.is_file():
                report.add(
                    "dev-variant-missing", "error", f"variant file {variant.path!r} does not exist", where
                )
            elif target.suffix != ".svg":
                report.add(
                    "dev-variant-not-svg", "error", f"variant file {variant.path!r} must be .svg", where
                )
            else:
                _check_variant_svg(target.read_text(encoding="utf-8"), where, report)


def _check_variant_svg(text: str, where: str, report: Report) -> None:
    for issue in svgtools.scan_safety(text):
        report.add(issue.code, "error", issue.message, where)
    try:
        svgtools.parse(text)
    except svgtools.ParseError as exc:
        report.add("svg-invalid", "error", f"not well-formed XML: {exc}", where)
        return
    if svgtools.is_animated(text) and (
        not svgtools.has_reduced_motion_block(text) or animation.unguarded_animation(text)
    ):
        report.add(
            "reduced-motion-missing",
            "error",
            "the variant animates but is not guarded by `prefers-reduced-motion` (WCAG 2.3.3)",
            where,
        )


def _check_book(kit: Path, brand: Brand, report: Report) -> None:
    for download in brand.book.downloads:
        target = _inside(kit, download.path, brand.family_dirs)
        if target is None:
            report.add("download-path", "error", "download path leaves the kit directory", download.path)
        elif not target.is_file() and not download.path.startswith(f"{GENERATED_DIR}/"):
            report.add(  # a missing generated/ file is the `not-built` warning's business
                "download-missing",
                "warning",
                "the download target does not exist (run `brandforge build`?)",
                download.path,
            )
    for section in brand.book.sections:
        for code, rel in section.files.items():
            where = f"book.sections.{section.id}.files.{code}"
            target = _inside(kit, rel, brand.family_dirs)
            if target is None or not target.is_file():
                report.add(
                    "section-missing", "error", f"section file {rel!r} is missing or outside the kit", where
                )
            elif target.suffix.lower() not in {".md", ".html"}:
                report.add("section-type", "error", f"section file {rel!r} must be .md or .html", where)
            else:
                text = target.read_text(encoding="utf-8")
                report.findings.extend(
                    Finding("section-unsafe", "error", f"{reason} in {rel}", where)
                    for reason in booktext.unsafe(text, target.suffix)
                )


def _check_contrast(kit: Path, brand: Brand, report: Report) -> None:
    report.contrast = contrast_rows(brand)
    if not report.contrast:
        report.add(
            "contrast-none", "warning", "no text or UI colour pairs are declared under `pairs`", "brand.yaml"
        )
    for row in report.contrast:
        if not row.passes_declared:
            report.add(
                "contrast-fail",
                "error",
                f"{row.theme}: {row.fg} {row.fg_hex} on {row.bg} {row.bg_hex} is {row.ratio:.2f}:1, "
                f"needs {row.required}:1 ({row.kind}, {row.level.upper()})",
                "brand.yaml",
            )
    toolbar = toolbar_rows(kit, brand)
    report.contrast.extend(toolbar)
    for row in toolbar:
        if not row.passes_declared:
            report.add(
                "extension-contrast",
                "warning",
                f"{row.fg} on the {row.bg} {row.bg_hex}: its best colour {row.fg_hex} is {row.ratio:.2f}:1, "
                f"needs {row.required}:1 (change icons.background_role or the mark colours)",
                "brand.yaml",
            )
    terminal = terminal_rows(brand)
    report.contrast.extend(terminal)
    for row in terminal:
        if not row.passes_declared:
            report.add(
                "terminal-contrast",
                "error",
                f"{row.theme}: text role {row.fg} {row.fg_hex} is under {row.required}:1 on both terminal "
                f"backgrounds ({row.use.removeprefix('Terminal text (').removesuffix(')')})",
                f"roles.{row.fg}",
            )
    _check_banner(kit, brand, report)


def _check_banner(kit: Path, brand: Brand, report: Report) -> None:
    """The README banner text reads on GitHub's light and dark page; a banner without a font is the mark only."""
    face = banner.load_face(kit, brand)
    if face is None:
        if any(asset.form == "mark" for asset in brand.assets):
            report.add(
                "banner-no-font",
                "warning",
                "no font file in the kit: the README banner and social cards show the mark only "
                "(add `files` to a `fonts` family)",
                "brand.yaml",
            )
        return
    language = brand.default_language
    missing = face.missing(brand.name[language] + brand.tagline[language])
    if missing:
        report.add(
            "banner-glyph-missing",
            "warning",
            f"the banner font has no glyph for {missing!r} in the {language} name or tagline: it draws an empty box "
            "(use a font file that covers them)",
            "brand.yaml",
        )
    rows = banner.contrast_rows(kit, brand)
    report.contrast.extend(rows)
    for row in rows:
        if not row.passes_declared:
            report.add(
                "banner-contrast",
                "warning",
                f"{row.fg} {row.fg_hex} on the {row.bg} page {row.bg_hex} is {row.ratio:.2f}:1, "
                f"needs {row.required}:1 (change the `ink` role)",
                "brand.yaml",
            )


def _light_of(brand: Brand, token: str) -> str:
    role = brand.roles.get(token)
    return role.light if role is not None else token


def _check_palette(brand: Brand, report: Report) -> None:
    seen: dict[str, tuple[str, str]] = {}
    for name, role in brand.roles.items():
        light = svgtools.normalise_hex(role.light)
        dark = svgtools.normalise_hex(role.dark)
        covered = {svgtools.normalise_hex(_light_of(brand, key)) for key in brand.colour_map}
        if light in seen and seen[light][1] != dark and light not in covered:
            report.add(
                "colour-map-ambiguous",
                "warning",
                f"roles {seen[light][0]!r} and {name!r} share the light value {light} but differ in dark "
                f"({seen[light][1]} vs {dark}); masters get the first role's dark value. Pick one per asset in "
                f"`assets[].colour_map` or `colour_map`, or give the asset a `dark_path` master",
                "brand.yaml",
            )
        seen.setdefault(light, (name, dark))


def _check_cvd(brand: Brand, report: Report) -> None:
    for row in cvd_rows(brand):
        if not row.passes:
            report.add(
                "cvd-indistinct",
                "warning",
                f"{row.theme}, {row.simulation}: {row.first} {row.first_hex} and {row.second} {row.second_hex} "
                f"differ by only {row.delta_e:.1f} (CIEDE2000), needs {row.minimum:g}; do not rely on colour alone",
                "brand.yaml",
            )


def _check_fonts(kit: Path, brand: Brand, report: Report) -> None:
    for name, font in brand.fonts.items():
        if not is_generic(font.fallback[-1]):
            report.add(
                "font-fallback-generic",
                "warning",
                f"font {name!r}: the fallback stack should end with a generic family (sans-serif, serif, monospace)",
                "brand.yaml",
            )
        if font.files:
            _check_font_files(kit, brand, name, font, report)


def _check_font_files(kit: Path, brand: Brand, name: str, font: Font, report: Report) -> None:
    if is_ofl(font):
        licence = _inside(kit, font.license_file, brand.family_dirs) if font.license_file else None
        if licence is None or not licence.is_file():
            report.add(
                "font-license-missing",
                "error",
                f"font {name!r}: licence {font.license} requires shipping its licence text; set `license_file` "
                f"to a file in the kit" + (f" ({font.license_file} not found)" if font.license_file else ""),
                "brand.yaml",
            )
    required = required_for(brand, font)
    for file in font.files:
        path = _inside(kit, file.path, brand.family_dirs)
        if path is None or not path.is_file():
            report.add(
                "font-file-missing", "error", f"font {name!r}: file {file.path} does not exist", file.path
            )
            continue
        if path.suffix.lower() != ".woff2" or path.read_bytes()[:4] != WOFF2_MAGIC:
            report.add(
                "font-not-woff2",
                "error",
                f"font {name!r}: {file.path} is not a woff2 file (convert it; woff2 is the only format served)",
                file.path,
            )
            continue
        try:
            missing = missing_chars(path, required, file.unicode_range)
        except Exception as exc:  # noqa: BLE001  # font parsers raise many types on a corrupt file
            report.add(
                "font-unreadable", "error", f"font {name!r}: {file.path} cannot be read ({exc})", file.path
            )
            continue
        if missing:
            report.add(
                "font-glyphs-missing",
                "error",
                f"font {name!r}: {file.path} lacks {len(missing)} required character(s): {_listed(missing)}",
                file.path,
            )


def _listed(chars: str) -> str:
    return " ".join(f"{c} (U+{ord(c):04X})" for c in chars)


def _inside(kit: Path, rel: str, family_dirs: tuple[str, ...] = ()) -> Path | None:
    return locate(kit, rel, family_dirs)


def _animated_text(text: str, asset: Asset, report: Report) -> str:
    """The file `build` writes for the asset: the master with its animation CSS (or the master itself)."""
    if asset.animation is None:
        return text
    for message in animation.problems(text, asset.animation):
        report.add("animation-invalid", "error", message, asset.path)
    return animation.render(text, asset.animation)


def _check_asset(kit: Path, brand: Brand, asset: Asset, report: Report) -> None:
    where = asset.path
    target = _inside(kit, asset.path, brand.family_dirs)
    if target is None:
        report.add("asset-path", "error", f"asset {asset.id!r} path leaves the kit directory", where)
        return
    if not target.is_file():
        report.add(
            "asset-missing", "error", f"asset {asset.id!r} is listed but the file does not exist", where
        )
        return
    if target.suffix != ".svg":
        report.add("asset-not-svg", "error", f"asset {asset.id!r}: masters must be .svg files", where)
        return
    text = _animated_text(target.read_text(encoding="utf-8"), asset, report)
    budget = asset.max_bytes or (
        brand.budgets.animated_svg_bytes if asset.is_animated else brand.budgets.svg_bytes
    )
    size = len(text.encode())
    if size > budget:
        report.add("svg-size", "error", f"{size} bytes is over the budget of {budget} bytes", where)
    for issue in svgtools.scan_safety(text):
        report.add(issue.code, "error", issue.message, where)
    try:
        root = svgtools.parse(text)
    except svgtools.ParseError as exc:
        report.add("svg-invalid", "error", f"not well-formed XML: {exc}", where)
        return
    box = svgtools.view_box(root)
    if box is None:
        report.add("svg-no-viewbox", "error", "the root <svg> needs a viewBox", where)
    elif asset.form in SQUARE_FORMS and abs(box[2] - box[3]) > SQUARE_TOLERANCE * max(box[2], box[3]):
        report.add(
            "svg-not-square",
            "warning",
            f"form {asset.form!r} should have a square viewBox ({box[2]:g}x{box[3]:g})",
            where,
        )
    _check_colours(brand, asset, text, report, where)
    _check_dark_master(kit, brand, asset, report)
    _check_lockup(kit, brand, asset, report)
    _check_dark_look(brand, asset, root, report, where)
    _check_motion(asset, text, report, where)
    _check_safe_zone(asset, root, report, where)


def _check_colours(brand: Brand, asset: Asset, text: str, report: Report, where: str) -> None:
    for value in sorted(svgtools.unsupported_colours(text)):
        report.add(
            "svg-colour-unsupported",
            "warning",
            f"colour {value!r} cannot be remapped for dark or mono variants; use #RRGGBB",
            where,
        )
    mapping = dark_mapping(brand, asset)
    unmapped = sorted(svgtools.used_colours(text) - set(mapping))
    if unmapped:
        report.add(
            "svg-colour-not-a-role",
            "warning",
            f"colours {', '.join(unmapped)} match no role's light value and stay the same in the dark variant",
            where,
        )


def _check_dark_look(brand: Brand, asset: Asset, root: svgtools.Element, report: Report, where: str) -> None:
    """A background tile that turns from dark to light (or back) under the colour mapping changes the look.

    A hand-made `dark_path` master is the author's choice; a maskable icon has no dark use.
    """
    if not asset.dark or asset.dark_path or asset.accept_dark_look or asset.form in {"maskable", "mono"}:
        return
    light = svgtools.tile_fill(root)
    if light is None:
        return
    dark = dark_mapping(brand, asset).get(light, light)
    flipped = (luminance(light) < MID_LUMINANCE) != (luminance(dark) < MID_LUMINANCE)
    if flipped and ratio(light, dark) >= LOOK_RATIO:
        report.add(
            "dark-look",
            "warning",
            f"asset {asset.id!r}: its background tile is {light} in light mode and {dark} in the dark variant, "
            f"so the mark looks very different; keep the colour (`colour_map: {{'{light}': '{light}'}}` on the "
            "asset), give a `dark_path` master, or accept the change with `accept_dark_look: true`",
            where,
        )


def _check_dark_master(kit: Path, brand: Brand, asset: Asset, report: Report) -> None:
    if asset.dark_path is None:
        return
    where = asset.dark_path
    target = _inside(kit, where, brand.family_dirs)
    if target is None or target.suffix != ".svg" or not target.is_file():
        report.add(
            "dark-master",
            "error",
            f"asset {asset.id!r}: dark_path must be an existing .svg in the kit",
            where,
        )
        return
    text = target.read_text(encoding="utf-8")
    for issue in svgtools.scan_safety(text):
        report.add(issue.code, "error", issue.message, where)
    try:
        svgtools.parse(text)
    except svgtools.ParseError as exc:
        report.add("svg-invalid", "error", f"not well-formed XML: {exc}", where)


def _check_lockup(kit: Path, brand: Brand, asset: Asset, report: Report) -> None:
    """A lockup whose text cannot be drawn as paths keeps `<text>`, so it looks different without the font."""
    for where, result in lockup.of_asset(kit, brand, asset):
        kept = f"asset {asset.id!r} keeps <text>, which depends on the viewer's fonts"
        if result.no_font:
            report.add(
                "lockup-no-font",
                "warning",
                f"no font file in the kit: {kept} (add `files` to a `fonts` family)",
                where,
            )
        if result.missing:
            report.add(
                "lockup-glyph-missing",
                "warning",
                f"the font has no glyph for {result.missing!r}: {kept} (use a font file that covers them)",
                where,
            )
        if result.unsupported:
            report.add("lockup-text-unsupported", "warning", f"{result.unsupported}: {kept}", where)


def _check_motion(asset: Asset, text: str, report: Report, where: str) -> None:
    animated = svgtools.is_animated(text)
    if animated and not svgtools.has_reduced_motion_block(text):
        report.add(
            "reduced-motion-missing",
            "error",
            "the SVG animates but has no `prefers-reduced-motion` block (WCAG 2.3.3, technique C39)",
            where,
        )
    if animated and animation.unguarded_animation(text):
        report.add(
            "reduced-motion-unguarded",
            "error",
            "CSS animation runs outside `@media (prefers-reduced-motion: no-preference)`, so the reduced-motion "
            "user does not get the still frame",
            where,
        )
    if asset.is_animated and not animated:
        report.add(
            "animated-not-animated", "warning", "declared animated but nothing in the SVG animates", where
        )
    if animated and not asset.is_animated:
        report.add("animated-undeclared", "warning", "the SVG animates; declare it `animated: true`", where)


def _check_safe_zone(asset: Asset, root: svgtools.Element, report: Report, where: str) -> None:
    radius = asset.safe_radius or SAFE_RADIUS.get(asset.form)
    if radius is None:
        return
    box = svgtools.view_box(root)
    extent = svgtools.measure_extent(root)
    if box is None or extent is None:
        return
    limit = radius * min(box[2], box[3])
    if extent.reach > limit + svgtools.SAFE_TOLERANCE * box[2]:
        report.add(
            "safe-zone-outside",
            "error",
            f"content reaches {extent.reach:.2f} from the centre; the {asset.form} safe zone is a circle of "
            f"radius {limit:.2f} ({radius:.0%} of the width)",
            where,
        )
    if extent.unverified:
        report.add(
            "safe-zone-unverified",
            "warning",
            "safe zone not fully verified (" + "; ".join(sorted(set(extent.unverified))) + "); "
            "only plain shapes without transforms are measured, so check these by eye in the preview",
            where,
        )


def _check_generated(kit: Path, brand: Brand, report: Report) -> None:
    manifest = kit / GENERATED_DIR / "manifest.json"
    if not manifest.is_file():
        report.add("not-built", "warning", "nothing is built yet; run `brandforge build`", GENERATED_DIR)
        return
    for record in records(brand):
        if record.generated and not (kit / record.path).is_file():
            report.add(
                "asset-missing",
                "error",
                f"generated asset {record.id!r} is missing; run `brandforge build`",
                record.path,
            )
    # Text outputs (tokens, variants, favicon) are cheap to recompute; PNG and ICO need resvg and are not compared.
    try:
        stale = build(kit, brand, dry=True, resvg_finder=lambda: None).stale
    except BuildError as exc:
        report.add(
            "generated-unchecked", "warning", f"cannot compare the generated files: {exc}", GENERATED_DIR
        )
        return
    for rel in stale:
        report.add("generated-stale", "warning", "differs from what `brandforge build` would write", rel)
