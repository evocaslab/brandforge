"""`brandkit preview`: one self-contained HTML page (no network) showing the whole kit."""

import base64
import json
from html import escape
from importlib import resources
from pathlib import Path

from . import __version__, svgtools
from .assets import AssetRecord, favicon_source, records, resolve
from .build import dark_mapping, plan, read_master
from .config import Asset, Brand
from .contrast import ContrastRow, contrast_rows
from .preview_text import SAMPLES, UI
from .tokens import font_stack

SIZES = (16, 32, 64)
CROPS = ("square", "circle", "rounded")
RESOLVE_FORMS = ("mark", "small-mark", "circle-safe", "still", "animated", "maskable", "mono", "favicon")
_FALLBACK_COLOURS = {
    "paper": ("#FFFFFF", "#101418"),
    "surface": ("#F3F5F7", "#1A2026"),
    "ink": ("#14181C", "#E8ECF0"),
    "muted": ("#4A5560", "#A8B3BE"),
    "primary": ("#0B5FFF", "#8AB4FF"),
    "on-primary": ("#FFFFFF", "#101418"),
    "focus": ("#0B5FFF", "#8AB4FF"),
}


def _text_for(table: dict[str, dict[str, str]], code: str) -> dict[str, str]:
    return table.get(code) or table.get(code.split("-", maxsplit=1)[0]) or table["en"]


def _spans(codes: tuple[str, ...], texts: dict[str, str]) -> str:
    """One `<span data-lang>` per language; CSS shows only the active one, so the page works without script."""
    return "".join(f'<span data-lang="{code}" lang="{code}">{escape(texts[code])}</span>' for code in codes)


class _Page:
    def __init__(self, brand: Brand) -> None:
        self.brand = brand
        self.codes = brand.codes

    def ui(self, key: str) -> str:
        return _spans(self.codes, {code: _text_for(UI, code)[key] for code in self.codes})

    def loc(self, texts: dict[str, str]) -> str:
        return _spans(self.codes, texts)


def _role(brand: Brand, name: str) -> tuple[str, str]:
    role = brand.roles.get(name)
    if role is None:
        return _FALLBACK_COLOURS[name]
    return role.light.upper(), role.dark.upper()


def _theme_css(brand: Brand) -> str:
    """Page variables (`--bk-*`) from the brand roles, switched like tokens.css."""
    names = list(_FALLBACK_COLOURS)
    light = [f"--bk-{n}:{_role(brand, n)[0]};" for n in names]
    dark = [f"--bk-{n}:{_role(brand, n)[1]};" for n in names]
    fonts = [f"--bk-font:{font_stack(brand.fonts['sans'])};"] if "sans" in brand.fonts else []
    fonts += [f"--bk-mono:{font_stack(brand.fonts['mono'])};"] if "mono" in brand.fonts else []
    derived_light = "--bk-line:color-mix(in srgb,var(--bk-ink) 14%,transparent);--bk-line-strong:color-mix(in srgb,var(--bk-ink) 45%,transparent);"
    paper_l, paper_d = _role(brand, "paper")
    tiles = f"--tile-light:{paper_l};--tile-dark:{paper_d};"
    return (
        f":root{{color-scheme:light;{''.join(light)}{''.join(fonts)}{derived_light}{tiles}}}"
        f'@media (prefers-color-scheme:dark){{:root:not([data-theme="light"]){{color-scheme:dark;{"".join(dark)}}}}}'
        f':root[data-theme="dark"]{{color-scheme:dark;{"".join(dark)}}}'
        f':root[data-theme="light"]{{color-scheme:light;{"".join(light)}}}'
    )


def _visibility_css(codes: tuple[str, ...]) -> str:
    return "".join(f':root[lang="{c}"] [data-lang]:not([data-lang="{c}"]){{display:none}}' for c in codes)


def _data_uri(svg: str) -> str:
    return "data:image/svg+xml;base64," + base64.b64encode(svg.encode()).decode()


def _adapt(svg: str, ink: str) -> str:
    return svg.replace("currentColor", ink)


def _segmented(page: _Page, group: str, items: list[tuple[str, str, str | None]], extra: str = "") -> str:
    """A radiogroup: (value, visible label HTML, aria-label or None). Behaviour is wired in preview.js."""
    label_id = f"lbl-{group}"
    buttons = "".join(
        f'<button type="button" role="radio" aria-checked="false" tabindex="-1" data-value="{escape(value)}"'
        + (f' aria-label="{escape(aria)}" lang="{escape(value)}"' if aria else "")
        + f">{label}</button>"
        for value, label, aria in items
    )
    return (
        f'<div class="ctl"><span class="ctl-label" id="{label_id}">{page.ui(group)}</span>'
        f'<div class="seg {extra}" role="radiogroup" aria-labelledby="{label_id}" data-group="{group}">{buttons}</div></div>'
    )


def _tiles(css: list[str], key: str, light_svg: str, dark_svg: str, ink: tuple[str, str]) -> tuple[str, str]:
    """Two CSS classes for one asset (on light, on dark); returns their class names."""
    names = (f"i{len(css)}l", f"i{len(css) + 1}d")
    css.append(f'.{names[0]}{{background-image:url("{_data_uri(_adapt(light_svg, ink[0]))}")}}')
    css.append(f'.{names[1]}{{background-image:url("{_data_uri(_adapt(dark_svg, ink[1]))}")}}')
    _ = key
    return names


def _tile_row(page: _Page, theme: str, cls: str) -> str:
    groups = "".join(
        '<div class="group">'
        + "".join(f'<span class="px s{size} c-{crop} {cls}" aria-hidden="true"></span>' for size in SIZES)
        + "</div>"
        for crop in CROPS
    )
    label = page.ui("on_light" if theme == "light" else "on_dark")
    return f'<div class="row-title">{label}</div><div class="tile tile-{theme}">{groups}</div>'


def _card(title_html: str, meta: str, rows: str, note: str = "") -> str:
    return f'<article class="card"><h3>{title_html}</h3><p class="meta">{meta}</p>{rows}{note}</article>'


def _asset_cards(page: _Page, kit: Path, css: list[str]) -> tuple[str, dict[str, int]]:
    brand = page.brand
    mapping = dark_mapping(brand)
    texts = plan(kit, brand).texts
    ink = (_role(brand, "ink")[0], _role(brand, "ink")[1])
    sizes: dict[str, int] = {}
    cards: list[str] = []

    def add(
        title: str | None,
        label: dict[str, str] | None,
        rel: str,
        form: str,
        light: str,
        dark: str,
        size: int,
        kind: str,
        *,
        mono: bool = False,
    ) -> None:
        names = _tiles(css, rel, light, dark, ink)
        heading = page.loc(label) if label else escape(title or rel)
        meta = f"<code>{escape(rel)}</code> · {escape(form)} · {size} B · {page.ui(kind)}"
        note = f'<p class="meta">{page.ui("mono_note")}</p>' if mono else ""
        cards.append(
            _card(
                heading,
                meta,
                _tile_row(page, "light", names[0]) + _tile_row(page, "dark", names[1]),
                note,
            )
        )

    for asset in brand.assets:
        master = read_master(kit, asset.path)
        light = svgtools.recolour(master, {})
        dark = svgtools.recolour(master, mapping) if asset.dark and asset.form != "mono" else light
        sizes[asset.path] = len(master.encode())
        add(
            None,
            asset.label or brand.name,
            asset.path,
            asset.form,
            light,
            dark,
            sizes[asset.path],
            "master",
            mono=asset.form == "mono",
        )
    for record in records(brand):
        if not record.generated or record.theme == "dark":
            continue
        master_id = favicon_source(brand) if record.id == "favicon" else record.id.removesuffix("-mono")
        asset = brand.asset_by_id(master_id or "")
        if asset is None:
            continue
        master = svgtools.recolour(read_master(kit, asset.path), {})
        dark = svgtools.recolour(master, mapping)
        if record.form == "mono":
            master, dark = svgtools.to_mono(master), svgtools.to_mono(master)
        sizes[record.path] = len(texts[record.path].encode())
        add(
            None,
            _label_of(brand, asset, record),
            record.path,
            record.form,
            master,
            dark,
            sizes[record.path],
            "generated",
            mono=record.form == "mono",
        )
    return f'<div class="cards">{"".join(cards)}</div>', sizes


def _label_of(brand: Brand, asset: Asset, record: AssetRecord) -> dict[str, str]:
    base = asset.label or brand.name
    suffix = {"mono": " (1 colour)", "favicon": " (favicon)"}.get(record.form, "")
    return {code: base[code] + suffix for code in brand.codes}


def _colour_tables(page: _Page, css: list[str]) -> str:
    brand = page.brand
    rows: list[str] = []
    for name, role in brand.roles.items():
        css.append(
            f".sw-l-{name}{{background:{role.light.upper()}}}.sw-d-{name}{{background:{role.dark.upper()}}}"
        )
        meaning = page.loc(role.meaning) if role.meaning else ""
        rows.append(
            f'<tr><th scope="row"><code>{escape(name)}</code></th>'
            f'<td class="num"><span class="sw sw-l-{name}"></span>{role.light.upper()}</td>'
            f'<td class="num"><span class="sw sw-d-{name}"></span>{role.dark.upper()}</td>'
            f"<td>{meaning}</td></tr>"
        )
    roles = (
        f'<div class="scroll" tabindex="0" role="region" aria-label="{escape(UI["en"]["scroll_label"])}"><table><thead><tr>'
        f"<th>{page.ui('role')}</th><th>{page.ui('light_value')}</th><th>{page.ui('dark_value')}</th>"
        f"<th>{page.ui('meaning')}</th></tr></thead><tbody>{''.join(rows)}</tbody></table></div>"
    )
    contrast = "".join(_contrast_row(page, row) for row in contrast_rows(brand))
    head = "".join(
        f"<th>{page.ui(k)}</th>" for k in ("theme_col", "pair", "kind", "ratio", "needs", "declared", "use")
    )
    table = (
        f'<div class="scroll" tabindex="0" role="region" aria-label="{escape(UI["en"]["scroll_label"])}"><table>'
        f"<thead><tr>{head}</tr></thead><tbody>{contrast}</tbody></table></div>"
    )
    return (
        f'<section id="colours"><h2>{page.ui("sec_colours")}</h2>{roles}</section>'
        f'<section id="contrast"><h2>{page.ui("sec_contrast")}</h2>{table}</section>'
    )


def _contrast_row(page: _Page, row: ContrastRow) -> str:
    verdict = (
        f'<span class="badge" data-mark="{"✓" if row.passes_declared else "✗"}">'
        f"{page.ui('pass' if row.passes_declared else 'fail')}</span>"
    )
    return (
        f"<tr><td>{page.ui(row.theme)}</td><td><code>{escape(row.fg)}</code> / <code>{escape(row.bg)}</code></td>"
        f"<td>{escape(row.kind)}</td>"
        f'<td class="num">{row.ratio:.2f}:1</td><td class="num">{row.required}:1 {row.level.upper()}</td>'
        f"<td>{verdict}</td><td>{escape(row.use)}</td></tr>"
    )


def _typography(page: _Page, css: list[str]) -> str:
    brand = page.brand
    cards: list[str] = []
    for name, font in brand.fonts.items():
        css.append(f".fam-{name}{{font-family:{font_stack(font)}}}")
        samples = "".join(
            f'<p class="sample-l fam-{name}" lang="{code}">{escape(SAMPLES.get(code.split("-")[0], SAMPLES["en"]))}</p>'
            for code in brand.codes
        )
        weights = "".join(
            f'<span class="fam-{name}" style="font-weight:{w}">{escape(font.family)} {w}</span>'
            for w in (400, 600, 700)
        )
        cards.append(
            f'<div class="font-card"><h3>{escape(font.family)} <code>{escape(name)}</code></h3>'
            f'<p class="stack">{page.ui("stack")}: <code>{escape(font_stack(font))}</code></p>'
            f'{samples}<div class="weights">{weights}</div></div>'
        )
    return f'<section id="type"><h2>{page.ui("sec_type")}</h2>{"".join(cards)}</section>'


def _animation(page: _Page, kit: Path) -> str:
    brand = page.brand
    animated = next((a for a in brand.assets if a.is_animated), None)
    if animated is None:
        return ""
    master = svgtools.recolour(read_master(kit, animated.path), {})
    dark = svgtools.recolour(master, dark_mapping(brand)) if animated.dark else master
    stage = f'<div id="anim" class="anim-stage"><span class="on-light">{master}</span><span class="on-dark">{dark}</span></div>'
    return (
        f'<section id="animation"><h2>{page.ui("sec_anim")}</h2><div class="anim-box">{stage}'
        f'<button type="button" class="btn" id="replay">{page.ui("replay")}</button></div>'
        f'<p class="meta" id="motion-note" hidden>{page.ui("motion_note")}</p></section>'
    )


def _resolver(page: _Page, kit: Path) -> str:
    brand = page.brand
    items = records(brand)
    combos = ((16, "light", False), (64, "light", False), (64, "dark", False), (64, "dark", True))
    head = "".join(
        f"<th>{size} px, {page.ui(theme)}{', ' + page.ui('reduced') if reduced else ''}</th>"
        for size, theme, reduced in combos
    )
    rows: list[str] = []
    for form in RESOLVE_FORMS:
        cells: list[str] = []
        for size, theme, reduced in combos:
            picked = resolve(items, form, size, theme, reduced_motion=reduced)
            cells.append(
                f"<td><code>{escape(picked.record.path)}</code></td>"
                if picked
                else f"<td>{page.ui('nothing')}</td>"
            )
        rows.append(f'<tr><th scope="row"><code>{form}</code></th>{"".join(cells)}</tr>')
    _ = kit
    return (
        f'<section id="resolve"><h2>{page.ui("sec_resolve")}</h2><p class="legend">{page.ui("resolve_legend")}</p>'
        f'<div class="scroll" tabindex="0" role="region" aria-label="{escape(UI["en"]["scroll_label"])}"><table><thead><tr><th>{page.ui("form")}</th>{head}</tr></thead>'
        f"<tbody>{''.join(rows)}</tbody></table></div></section>"
    )


def _files(page: _Page, sizes: dict[str, int]) -> str:
    rows: list[str] = []
    for record in records(page.brand):
        kind = "generated" if record.generated else "master"
        rows.append(
            f"<tr><td><code>{escape(record.path)}</code></td><td>{escape(record.form)}</td><td>{escape(record.theme)}</td>"
            f'<td>{page.ui(kind)}</td><td class="num">{sizes.get(record.path, 0)}</td></tr>'
        )
    head = "".join(f"<th>{page.ui(k)}</th>" for k in ("path", "form", "theme_col", "master", "bytes"))
    return (
        f'<section id="files"><h2>{page.ui("sec_files")}</h2><div class="scroll" tabindex="0" role="region" '
        f'aria-label="{escape(UI["en"]["scroll_label"])}"><table><thead><tr>{head}</tr></thead><tbody>{"".join(rows)}</tbody></table></div></section>'
    )


def render_preview(kit: Path, brand: Brand) -> str:
    """The whole page as a string. Reads the masters, writes nothing."""
    page = _Page(brand)
    codes = brand.codes
    css: list[str] = []
    cards, sizes = _asset_cards(page, kit, css)
    mapping = dark_mapping(brand)
    logo_asset = brand.asset_by_id("mark") or brand.assets[0]
    logo = svgtools.recolour(read_master(kit, logo_asset.path), {})
    logo_dark = svgtools.recolour(logo, mapping)
    name_default = brand.name[brand.default_language]
    switcher_lang = _segmented(
        page,
        "language",
        [(lang.code, escape(lang.label), lang.name or lang.label) for lang in brand.languages],
    )
    switcher_theme = _segmented(
        page, "theme", [(value, page.ui(value), None) for value in ("light", "dark", "system")], "theme"
    )
    body = (
        f'<a class="skip" href="#main">{page.ui("skip")}</a>'
        f'<header class="bar"><div class="bar-inner"><div class="brand">'
        f'<img class="on-light" src="{_data_uri(logo)}" alt="{escape(name_default)}">'
        f'<img class="on-dark" src="{_data_uri(logo_dark)}" alt="{escape(name_default)}">'
        f"<span>{page.ui('page_title')}</span></div>"
        f'<div class="controls">{switcher_lang}{switcher_theme}</div></div></header>'
        f'<main id="main"><section class="hero"><h1>{page.loc(brand.name)}</h1><p class="tag">{page.loc(brand.tagline)}</p>'
        f'<dl class="texts"><dt>{page.ui("mission")}</dt><dd>{page.loc(brand.mission)}</dd>'
        f"<dt>{page.ui('vision')}</dt><dd>{page.loc(brand.vision)}</dd></dl></section>"
        f'<section id="assets"><h2>{page.ui("sec_assets")}</h2><p class="legend">{page.ui("assets_legend")}</p>{cards}</section>'
        f"{_animation(page, kit)}{_colour_tables(page, css)}{_typography(page, css)}{_resolver(page, kit)}{_files(page, sizes)}"
        f"</main><footer>{page.ui('footer')} v{__version__}</footer>"
    )
    script = (
        resources.files("brandkit")
        .joinpath("templates/preview.js")
        .read_text(encoding="utf-8")
        .replace("__LANGS__", json.dumps(list(codes)))
        .replace("__DEFAULT__", json.dumps(brand.default_language))
    )
    base_css = resources.files("brandkit").joinpath("templates/preview.css").read_text(encoding="utf-8")
    style = _theme_css(brand) + _visibility_css(codes) + base_css + "".join(css)
    return (
        f'<!doctype html>\n<html lang="{escape(brand.default_language)}"><head><meta charset="utf-8">'
        '<meta name="viewport" content="width=device-width, initial-scale=1">'
        '<meta name="color-scheme" content="light dark">'
        f"<title>{escape(name_default)} · brandkit</title><style>{style}</style><script>{script}</script></head>"
        f"<body>{body}</body></html>\n"
    )
