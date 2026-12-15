"""`brandforge book`: the brand book as one self-contained HTML page (no network), or as an embeddable fragment."""

import base64
import json
import mimetypes
import re
from html import escape
from importlib import resources
from pathlib import Path

from . import __version__, animation, booktext, devtab, lockup, svgtools
from .assets import AssetRecord, favicon_source, records, resolve
from .build import dark_version, plan, read_master
from .config import Asset, Brand, CoreValue, FontFile
from .contrast import ContrastRow, contrast_rows
from .cvd import CvdRow, cvd_rows
from .fonts import data_uri, embedded_size, font_faces, locate, size_text
from .preview_text import SAMPLES, UI
from .scope import scope_css, strip_comments
from .tokens import font_stack

SIZES = (16, 32, 64)
CROPS = ("square", "circle", "rounded")
RESOLVE_FORMS = ("mark", "small-mark", "circle-safe", "still", "animated", "maskable", "mono", "favicon")
FRAGMENT_ROOT = ".bk-book"
MAX_INLINE_DOWNLOAD = 512 * 1024
_ATTR = re.compile(r"^[A-Za-z_][\w:.-]*$")
_FALLBACK_COLOURS = {
    "paper": ("#FFFFFF", "#101418"),
    "surface": ("#F3F5F7", "#1A2026"),
    "ink": ("#14181C", "#E8ECF0"),
    "muted": ("#4A5560", "#A8B3BE"),
    "primary": ("#0B5FFF", "#8AB4FF"),
    "on-primary": ("#FFFFFF", "#101418"),
    "focus": ("#0B5FFF", "#8AB4FF"),
}

_SVG_ATTRS = (
    'viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="2" '
    'stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false"'
)


def _icon(css_class: str, body: str) -> str:
    return f'<svg class="{css_class}" {_SVG_ATTRS}>{body}</svg>'


_BODIES = {
    "light": '<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>',
    "dark": '<path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z"/>',
    "system": '<circle cx="12" cy="12" r="9"/><path d="M12 3a9 9 0 0 1 0 18z" fill="currentColor"/>',
    "globe": '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/>',
    "check": '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
    "print": '<path d="M6 9V3h12v6M6 18H4v-7h16v7h-2"/><rect x="6" y="14" width="12" height="7"/>',
}
ICONS = {name: _icon("ic ck" if name == "check" else "ic", body) for name, body in _BODIES.items()}
MODE_ICONS = {v: _icon(f"ic i-{v}", _BODIES[v]) for v in ("light", "dark", "system")}


def _text_for(table: dict[str, dict[str, str]], code: str) -> dict[str, str]:
    return table.get(code) or table.get(code.split("-", maxsplit=1)[0]) or table["en"]


def _spans(codes: tuple[str, ...], texts: dict[str, str]) -> str:
    """One `<span data-lang>` per language; CSS shows only the active one, so the page works without script."""
    return "".join(f'<span data-lang="{code}" lang="{code}">{escape(texts[code])}</span>' for code in codes)


def _blocks(codes: tuple[str, ...], html_by_code: dict[str, str]) -> str:
    return "".join(f'<div data-lang="{c}" lang="{c}">{html_by_code[c]}</div>' for c in codes)


class _Page:
    def __init__(
        self, brand: Brand, idp: str = "", *, scripted: bool = True, embed_fonts: bool = True
    ) -> None:
        self.brand = brand
        self.codes = brand.codes
        self.idp = idp
        self.scripted = scripted  # False: no replay or loop buttons (nothing would run them)
        self.embed_fonts = embed_fonts  # False: no `@font-face` rules; the host inlines the font files

    def ui(self, key: str) -> str:
        return _spans(self.codes, {code: _text_for(UI, code)[key] for code in self.codes})

    def loc(self, texts: dict[str, str]) -> str:
        return _spans(self.codes, texts)

    def sid(self, name: str) -> str:
        return f'id="{self.idp}{name}"'


def _role(brand: Brand, name: str) -> tuple[str, str]:
    role = brand.roles.get(name)
    if role is None:
        return _FALLBACK_COLOURS[name]
    return role.light.upper(), role.dark.upper()


def _vars(brand: Brand) -> tuple[str, str]:
    names = list(dict.fromkeys([*_FALLBACK_COLOURS, *brand.roles]))
    light = "".join(f"--bk-{n}:{_role(brand, n)[0]};" for n in names) + f"--bk-bg:{_role(brand, 'paper')[0]};"
    dark = "".join(f"--bk-{n}:{_role(brand, n)[1]};" for n in names) + f"--bk-bg:{_role(brand, 'paper')[1]};"
    return light, dark


def _extras(brand: Brand) -> str:
    fonts = [f"--bk-font:{font_stack(brand.fonts['sans'])};"] if "sans" in brand.fonts else []
    fonts += [f"--bk-mono:{font_stack(brand.fonts['mono'])};"] if "mono" in brand.fonts else []
    derived = (
        "--bk-line:color-mix(in srgb,var(--bk-ink) 14%,transparent);"
        "--bk-line-strong:color-mix(in srgb,var(--bk-ink) 45%,transparent);"
    )
    paper_l, paper_d = _role(brand, "paper")
    return "".join(fonts) + derived + f"--tile-light:{paper_l};--tile-dark:{paper_d};"


def _theme_css(brand: Brand) -> str:
    """Page variables (`--bk-*`) from the brand roles, switched like tokens.css; print always uses light."""
    light, dark = _vars(brand)
    return (
        f":root{{color-scheme:light;{light}{_extras(brand)}}}"
        f'@media (prefers-color-scheme:dark){{:root:not([data-theme="light"]){{color-scheme:dark;{dark}}}}}'
        f':root[data-theme="dark"]{{color-scheme:dark;{dark}}}'
        f':root[data-theme="light"]{{color-scheme:light;{light}}}'
        f"@media print{{:root:root:root:root{{color-scheme:light;{light}--tile-dark:{_role(brand, 'paper')[0]};}}}}"
    )


def _theme_css_scoped(brand: Brand, theme_attr: str) -> str:
    light, dark = _vars(brand)
    root = FRAGMENT_ROOT
    return (
        f"{root}{{color-scheme:light;{light}{_extras(brand)}}}"
        f'@media (prefers-color-scheme:dark){{:root:not([{theme_attr}="light"]) {root}{{color-scheme:dark;{dark}}}}}'
        f':root[{theme_attr}="dark"] {root}{{color-scheme:dark;{dark}}}'
        f':root[{theme_attr}="light"] {root}{{color-scheme:light;{light}}}'
        f"@media print{{{root}{root}{root}{root}{{color-scheme:light;{light}--tile-dark:{_role(brand, 'paper')[0]};}}}}"
    )


def _visibility_css(codes: tuple[str, ...]) -> str:
    return "".join(f':root[lang="{c}"] [data-lang]:not([data-lang="{c}"]){{display:none}}' for c in codes)


def _visibility_css_scoped(brand: Brand, lang_attr: str) -> str:
    root = FRAGMENT_ROOT
    out = [f'{root} [data-lang]:not([data-lang="{brand.default_language}"]){{display:none}}']
    for code in brand.codes:
        out.append(f'[{lang_attr}="{code}"] {root} [data-lang]{{display:none}}')
        out.append(f'[{lang_attr}="{code}"] {root} [data-lang="{code}"]{{display:revert}}')
    return "".join(out)


def _data_uri(svg: str) -> str:
    return "data:image/svg+xml;base64," + base64.b64encode(svg.encode()).decode()


def _adapt(svg: str, ink: str) -> str:
    return svg.replace("currentColor", ink)


def _menu_button(page: _Page, group: str, icon: str, extra: str) -> str:
    return (
        f'<button type="button" class="mbtn" aria-haspopup="menu" aria-expanded="false">{icon}{extra}'
        f'<span class="sr">{page.ui(group)}</span></button>'
    )


def _menu(group: str, button: str, items: str) -> str:
    return (
        f'<div class="menu" data-menu="{group}">{button}'
        f'<div class="mlist" role="menu" hidden>{items}</div></div>'
    )


def _theme_menu(page: _Page) -> str:
    icons = "".join(MODE_ICONS[v] for v in ("light", "dark", "system"))
    state = "".join(f'<span class="cm cm-{v}">: {page.ui(v)}</span>' for v in ("light", "dark", "system"))
    button = (
        '<button type="button" class="mbtn" aria-haspopup="menu" aria-expanded="false">'
        f'{icons}<span class="sr">{page.ui("theme")}{state}</span></button>'
    )
    items = "".join(
        f'<button type="button" role="menuitemradio" class="mitem" aria-checked="false" tabindex="-1" '
        f'data-value="{v}">{ICONS[v]}<span>{page.ui(v)}</span>{ICONS["check"]}</button>'
        for v in ("light", "dark", "system")
    )
    return _menu("theme", button, items)


def _language_menu(page: _Page) -> str:
    brand = page.brand
    if len(brand.languages) < 2:
        return ""
    shown = page.loc({lang.code: lang.label for lang in brand.languages})
    button = _menu_button(page, "language", ICONS["globe"], f"<span>{shown}</span>")
    items = "".join(
        f'<button type="button" role="menuitemradio" class="mitem" aria-checked="false" tabindex="-1" '
        f'data-value="{escape(lang.code)}" lang="{escape(lang.code)}">{ICONS["globe"]}'
        f"<span>{escape(lang.name or lang.label)}</span>{ICONS['check']}</button>"
        for lang in brand.languages
    )
    return _menu("language", button, items)


def _print_button(page: _Page) -> str:
    return (
        f'<button type="button" class="btn" id="print">{ICONS["print"]}<span>{page.ui("print")}</span></button>'
        f'<p id="print-note" role="status" hidden>{page.ui("print_note")}</p>'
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
    texts = plan(kit, brand).texts
    ink = (_role(brand, "ink")[0], _role(brand, "ink")[1])
    sizes: dict[str, int] = {}
    cards: list[str] = []

    def add(
        label: dict[str, str],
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
        meta = (
            escape(form)
            if brand.book.audience == "client"
            else f"<code>{escape(rel)}</code> · {escape(form)} · {size} B · {page.ui(kind)}"
        )
        note = f'<p class="meta">{page.ui("mono_note")}</p>' if mono else ""
        rows = _tile_row(page, "light", names[0]) + _tile_row(page, "dark", names[1])
        cards.append(_card(page.loc(label), meta, rows, note))

    for asset in brand.assets:
        source = read_master(kit, asset.path)
        master = lockup.drawn(kit, brand, asset, source)
        light = svgtools.recolour(master, {})
        dark = dark_version(kit, brand, asset, master) if asset.dark and asset.form != "mono" else light
        sizes[asset.path] = len(source.encode())
        add(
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
        sizes[record.path] = len(texts[record.path].encode())
        if record.form == "animated":  # the generated file is the master plus CSS; its card is the master's
            continue
        master = svgtools.recolour(lockup.drawn(kit, brand, asset, read_master(kit, asset.path)), {})
        dark = dark_version(kit, brand, asset, master)
        if record.form == "mono":
            master, dark = svgtools.to_mono(master), svgtools.to_mono(master)
        add(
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
    """The asset label with the variant named in each language (a UI string, so it is translated)."""
    base = asset.label or brand.name
    key = {"mono": "variant_mono", "favicon": "variant_favicon"}.get(record.form)
    if key is None:
        return dict(base)
    return {code: f"{base[code]} ({_text_for(UI, code)[key]})" for code in brand.codes}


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
        f"<section {page.sid('colours')}><h2>{page.ui('sec_colours')}</h2>{roles}</section>"
        f"<section {page.sid('contrast')}><h2>{page.ui('sec_contrast')}</h2>{table}</section>"
        f"{_cvd_section(page, css)}"
    )


def _cvd_section(page: _Page, css: list[str]) -> str:
    """Status swatches as seen normally and under each simulation, labelled with text, for both themes."""
    rows = cvd_rows(page.brand, with_normal=True)
    if not rows:
        return ""
    seen: set[str] = {c.split("{", maxsplit=1)[0] for c in css}
    body: list[str] = []
    for row in rows:
        swatches = ""
        for name, hex_colour in ((row.first, row.first_hex), (row.second, row.second_hex)):
            cls = f"cv-{hex_colour.lstrip('#')}"
            if f".{cls}" not in seen:
                seen.add(f".{cls}")
                css.append(f".{cls}{{background:{hex_colour}}}")
            swatches += f'<span class="sw {cls}"></span><code>{escape(name)}</code> {hex_colour} '
        body.append(_cvd_row(page, row, swatches))
    head = "".join(
        f"<th>{page.ui(k)}</th>" for k in ("theme_col", "sim", "pair", "delta_e", "minimum", "declared")
    )
    return (
        f'<section {page.sid("cvd")}><h2>{page.ui("sec_cvd")}</h2><p class="legend">{page.ui("cvd_legend")}</p>'
        f'<div class="scroll" tabindex="0" role="region" aria-label="{escape(UI["en"]["scroll_label"])}"><table>'
        f"<thead><tr>{head}</tr></thead><tbody>{''.join(body)}</tbody></table></div></section>"
    )


def _cvd_row(page: _Page, row: CvdRow, swatches: str) -> str:
    verdict = (
        f'<span class="badge" data-mark="{"✓" if row.passes else "✗"}">'
        f"{page.ui('pass' if row.passes else 'fail')}</span>"
    )
    return (
        f"<tr><td>{page.ui(row.theme)}</td><td>{page.ui('sim_' + row.simulation)}</td><td>{swatches}</td>"
        f'<td class="num">{row.delta_e:.1f}</td><td class="num">{row.minimum:g}</td><td>{verdict}</td></tr>'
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


def _typography(page: _Page, kit: Path, css: list[str]) -> str:
    brand = page.brand
    cards: list[str] = []

    def embedded(file: FontFile) -> str | None:
        path = locate(kit, file.path, brand.family_dirs)
        return data_uri(path) if path is not None and path.is_file() else None

    if page.embed_fonts:
        css.extend(font_faces(brand, embedded))
    count, size = embedded_size(kit, brand)
    note = (
        _spans(
            page.codes,
            {
                code: _text_for(UI, code)["fonts_embedded"].format(size=size_text(count, size))
                for code in page.codes
            },
        )
        if count
        else ""
    )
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
    note_html = f'<p class="stack">{note}</p>' if note else ""
    return f"<section {page.sid('type')}><h2>{page.ui('sec_type')}</h2>{''.join(cards)}{note_html}</section>"


def _anim_cell(page: _Page, kit: Path, asset: Asset, text: str) -> str:
    """One animated asset: large `<img>` stage (light and dark), what it is for, how long, and a Replay button.

    The SVG goes in as a data-URI `<img>`, not inline: several animated SVGs in one page would otherwise share class
    names and keyframes, and an `<img>` keeps its CSS to itself (so the fragment needs no scoping for it).
    """
    light = svgtools.recolour(text, {})
    dark = light
    if asset.dark and asset.dark_path:
        source = read_master(kit, asset.dark_path)
        dark = svgtools.recolour(animation.render(source, asset.animation) if asset.animation else source, {})
    elif asset.dark:
        dark = dark_version(kit, page.brand, asset, light)
    box = svgtools.view_box(svgtools.parse(light))
    wide = box is not None and box[2] > 1.5 * box[3]
    loops = "infinite" in light
    label = asset.label or page.brand.name
    images = f'<img class="on-light" alt="" src="{_data_uri(light)}"><img class="on-dark" alt="" src="{_data_uri(dark)}">'
    kind = page.ui("anim_loops" if loops else "anim_once")
    note = f"<p>{page.loc(asset.note)}</p>" if asset.note else ""
    name = escape(Path(asset.built_path).name)
    meta = f'<p class="meta">{kind} · <code>{name}</code> · {len(light.encode()) / 1024:.1f} KB</p>'
    sr = f'<span class="sr">: {page.loc(label)}</span>'
    button = f'<button type="button" class="btn replay">{page.ui("replay")}{sr}</button>'
    if not loops:  # an endless animation has nothing to loop
        button += (
            f' <button type="button" class="btn loop" aria-pressed="false">{page.ui("loop")}{sr}</button>'
        )
    actions = f"<div class='anim-actions'>{button}</div>" if page.scripted else ""
    classes = "anim-cell" + (" is-wide" if wide else "") + (" is-loop" if loops else "")
    return (
        f'<figure class="{classes}"><div class="anim-stage">{images}</div>'
        f"<figcaption><h3>{page.loc(label)}</h3>{note}{meta}{actions}</figcaption></figure>"
    )


def _anim_script(html: str) -> str:
    """The replay script (`templates/anim.js`) when the page has animation cells; it goes after them."""
    if 'class="anim-cell' not in html:
        return ""
    return f"<script>{resources.files('brandforge').joinpath('templates/anim.js').read_text(encoding='utf-8')}</script>"


def _animation(page: _Page, kit: Path, texts: dict[str, str]) -> str:
    """The animation section: every animated asset in its own large cell, replayed by a button or when scrolled to."""
    cells = [
        _anim_cell(page, kit, asset, texts.get(asset.built_path) or read_master(kit, asset.path))
        for asset in page.brand.assets
        if asset.is_animated
    ]
    if not cells:
        return ""
    return (
        f'<section {page.sid("animation")}><h2>{page.ui("sec_anim")}</h2><p class="legend">{page.ui("anim_legend")}</p>'
        f'<div class="anim-grid">{"".join(cells)}</div>'
        f'<p class="meta motion-note">{page.ui("motion_note")}</p></section>'
    )


def _resolver(page: _Page) -> str:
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
    return (
        f'<section {page.sid("resolve")}><h2>{page.ui("sec_resolve")}</h2><p class="legend">{page.ui("resolve_legend")}</p>'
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
        f'<section {page.sid("files")}><h2>{page.ui("sec_files")}</h2><div class="scroll" tabindex="0" role="region" '
        f'aria-label="{escape(UI["en"]["scroll_label"])}"><table><thead><tr>{head}</tr></thead><tbody>{"".join(rows)}</tbody></table></div></section>'
    )


# --- brand-book sections (all optional, from brand.yaml `book`) ---


def _mark_pair(page: _Page, kit: Path, asset_id: str, attrs: str = "") -> str:
    brand = page.brand
    asset = brand.asset_by_id(asset_id) or brand.assets[0]
    light = svgtools.recolour(read_master(kit, asset.path), {})
    dark = dark_version(kit, brand, asset, light) if asset.dark else light
    return (
        f'<span class="on-light"><img src="{_data_uri(light)}" alt="" {attrs}></span>'
        f'<span class="on-dark"><img src="{_data_uri(dark)}" alt="" {attrs}></span>'
    )


def _story(page: _Page) -> str:
    story = page.brand.book.story
    if story is None:
        return ""
    body = _blocks(
        page.codes, {c: f'<div class="prose">{booktext.paragraphs(story[c])}</div>' for c in page.codes}
    )
    return f"<section {page.sid('story')}><h2>{page.ui('sec_story')}</h2>{body}</section>"


def _candidates(page: _Page) -> str:
    items = page.brand.book.candidates
    if not items:
        return ""
    rows = "".join(
        f'<tr><td class="chosen">{escape(c.name)}'
        + (f' <span class="badge" data-mark="✓">{page.ui("chosen")}</span>' if c.chosen else "")
        + f"</td><td>{page.loc(c.note) if c.note else ''}</td></tr>"
        for c in items
    )
    return (
        f'<section {page.sid("candidates")}><h2>{page.ui("sec_candidates")}</h2><div class="scroll" tabindex="0" '
        f'role="region" aria-label="{escape(UI["en"]["scroll_label"])}"><table class="cand"><thead><tr>'
        f"<th>{page.ui('candidate')}</th><th>{page.ui('note')}</th></tr></thead><tbody>{rows}</tbody></table></div></section>"
    )


def _usage(page: _Page, kit: Path) -> str:
    usage = page.brand.book.usage
    if usage is None:
        return ""
    parts: list[str] = []
    space = usage.clear_space
    if space is not None:
        width = 96
        pad = round(space.fraction * width)
        note = f"<p>{page.loc(space.note)}</p>" if space.note else ""
        parts.append(
            f'<h3>{page.ui("clear_space")}</h3><div class="cs-wrap"><div class="cs" style="padding:{pad}px">'
            f"{_mark_pair(page, kit, space.asset, f'width={width!s}')}</div>{note}</div>"
        )
    if usage.min_sizes:
        figs = "".join(
            f"<figure>{_mark_pair(page, kit, m.asset, f'width={m.px!s} height={m.px!s}')}<figcaption>{m.px} px"
            + (f" · {m.mm:g} mm" if m.mm else "")
            + (f" · {page.loc(m.note)}" if m.note else "")
            + "</figcaption></figure>"
            for m in usage.min_sizes
        )
        parts.append(f'<h3>{page.ui("min_size")}</h3><div class="minrow">{figs}</div>')
    if usage.rules:
        figs = "".join(
            f'<figure class="rule-{r.kind}"><div class="ex ex-{r.treatment}"'
            + (f' style="background:var(--bk-{r.background})"' if r.background else "")
            + f">{_mark_pair(page, kit, r.asset)}</div><figcaption><strong>{page.ui(r.kind)}</strong> "
            f"{page.loc(r.text)}</figcaption></figure>"
            for r in usage.rules
        )
        parts.append(f'<div class="rules">{figs}</div>')
    return f"<section {page.sid('usage')}><h2>{page.ui('sec_usage')}</h2>{''.join(parts)}</section>"


def _download_href(kit: Path, rel: str, *, inline: bool) -> str | None:
    target = kit / rel
    if not target.is_file():
        return None
    if not inline:
        return rel.removeprefix("generated/") if rel.startswith("generated/") else f"../{rel}"
    data = target.read_bytes()
    if len(data) > MAX_INLINE_DOWNLOAD:
        return None
    kind = mimetypes.guess_type(rel)[0] or "application/octet-stream"
    return f"data:{kind};base64," + base64.b64encode(data).decode()


def _downloads(page: _Page, kit: Path, *, inline: bool) -> str:
    items: list[str] = []
    for d in page.brand.book.downloads:
        href = _download_href(kit, d.path, inline=inline)
        if href is None:
            continue
        name = escape(Path(d.path).name)
        items.append(
            f'<li><a href="{escape(href)}" download="{name}">{page.loc(d.label)}<code>{name}</code></a></li>'
        )
    if not items:
        return ""
    return f'<section {page.sid("downloads")}><h2>{page.ui("sec_downloads")}</h2><ul class="dlist">{"".join(items)}</ul></section>'


def _legal(page: _Page) -> str:
    """The legal section: the owner, the artwork licence and the localized trademark notice."""
    legal = page.brand.legal
    if legal is None:
        return ""
    notice = (
        _blocks(
            page.codes,
            {c: f'<div class="prose">{booktext.paragraphs(legal.trademark[c])}</div>' for c in page.codes},
        )
        if legal.trademark is not None
        else ""
    )
    facts = (
        f'<dl class="texts"><dt>{page.ui("legal_owner")}</dt><dd>{escape(legal.owner)}</dd>'
        f"<dt>{page.ui('legal_licence')}</dt><dd><code>{escape(legal.artwork_license)}</code></dd></dl>"
    )
    return f"<section {page.sid('legal')}><h2>{page.ui('sec_legal')}</h2>{facts}{notice}</section>"


def _voice(page: _Page) -> str:
    """The voice section: personality pairs, do/don't examples, banned words (per language) and spellings."""
    voice = page.brand.voice
    if voice is None:
        return ""
    parts: list[str] = []
    if voice.personality:
        rows = "".join(
            f"<dt>{page.loc(t.is_)}</dt><dd>{page.ui('voice_not')} {page.loc(t.not_)}</dd>"
            for t in voice.personality
        )
        parts.append(f'<h3>{page.ui("voice_personality")}</h3><dl class="texts">{rows}</dl>')
    if voice.do_dont:
        rows = "".join(
            f"<tr><td>{page.loc(p.do)}</td><td>{page.loc(p.dont)}</td></tr>" for p in voice.do_dont
        )
        parts.append(
            f'<h3>{page.ui("voice_do_dont")}</h3><div class="scroll" tabindex="0" role="region" '
            f'aria-label="{escape(UI["en"]["scroll_label"])}"><table><thead><tr><th>{page.ui("do")}</th>'
            f"<th>{page.ui('dont')}</th></tr></thead><tbody>{rows}</tbody></table></div>"
        )
    if any(voice.banned.values()):
        by_code: dict[str, str] = {}
        for code in page.codes:
            rows = "".join(
                f"<dt><code>{escape(b.word)}</code></dt><dd>"
                + (f"{page.ui('voice_use')}: <strong>{escape(b.use)}</strong>" if b.use else "-")
                + "</dd>"
                for b in voice.banned.get(code, [])
            )
            by_code[code] = f'<dl class="texts">{rows}</dl>' if rows else ""
        parts.append(f"<h3>{page.ui('voice_banned')}</h3>{_blocks(page.codes, by_code)}")
    if voice.spellings:
        names = " ".join(f"<code>{escape(s)}</code>" for s in voice.spellings)
        parts.append(f"<h3>{page.ui('voice_spellings')}</h3><p>{names}</p>")
    if not parts:
        return ""
    return f"<section {page.sid('brand-voice')}><h2>{page.ui('sec_voice')}</h2>{''.join(parts)}</section>"


def _custom_sections(page: _Page, kit: Path) -> str:
    out: list[str] = []
    for section in page.brand.book.sections:
        html: dict[str, str] = {}
        for code in page.codes:
            rel = section.files.get(code) or section.files[page.brand.default_language]
            path = kit / rel
            html[code] = (
                f'<div class="prose">{booktext.render(path.read_text(encoding="utf-8"), path.suffix)}</div>'
            )
        out.append(
            f"<section {page.sid(section.id)}><h2>{page.loc(section.title)}</h2>{_blocks(page.codes, html)}</section>"
        )
    return "".join(out)


def _hero(page: _Page, tag: str) -> str:
    brand = page.brand
    return (
        f'<section class="hero"><{tag} {page.sid("title")}>{page.loc(brand.name)}</{tag}><p class="tag">{page.loc(brand.tagline)}</p>'
        f'<dl class="texts"><dt>{page.ui("mission")}</dt><dd>{page.loc(brand.mission)}</dd>'
        f"<dt>{page.ui('vision')}</dt><dd>{page.loc(brand.vision)}</dd>{_values(page)}</dl></section>"
    )


def _values(page: _Page) -> str:
    """The values after mission and vision; nothing for a kit without them."""
    family = _family_values(page)
    if not page.brand.values:
        return f"<dt>{page.ui('values')}</dt><dd>{family}</dd>" if family else ""
    items = "".join(
        f"<li><strong>{page.loc(value.word)}</strong>: {page.loc(value.line)} {page.loc(value.behaviour)}"
        f"{_costs(page, value)}</li>"
        for value in page.brand.values
    )
    return f"<dt>{page.ui('values')}</dt><dd><ul>{items}</ul>{family}</dd>"


def _costs(page: _Page, value: CoreValue) -> str:
    """What the value gives up, when the kit says so."""
    return f" <em>{page.ui('costs')}: {page.loc(value.costs)}</em>" if value.costs else ""


def _family_values(page: _Page) -> str:
    """A product kit's pointer to the family brand: its values are implied, never copied into this kit."""
    extends = page.brand.extends
    if extends is None:
        return ""
    return f'<p class="family-values">{page.ui("family_values")} <a href="{escape(extends, quote=True)}">{escape(extends)}</a></p>'


_REGION = re.compile(r'<h([23])>|<div class="scroll" tabindex="0" role="region" aria-label="[^"]*">')


def _name_regions(page: _Page, html: str) -> str:
    """Name each scrollable table region by the heading above it (a landmark name must be unique on the page)."""
    count = [0]
    heading = [""]

    def repl(match: re.Match[str]) -> str:
        if match.group(1):
            count[0] += 1
            heading[0] = f"{page.idp}h-{count[0]}"
            return f'<h{match.group(1)} id="{heading[0]}">'
        if not heading[0]:
            return match.group(0)
        return f'<div class="scroll" tabindex="0" role="region" aria-labelledby="{heading[0]}">'

    return _REGION.sub(repl, html)


def _sections(page: _Page, kit: Path, css: list[str], *, hero_tag: str, standalone: bool) -> str:
    return _name_regions(page, _sections_html(page, kit, css, hero_tag=hero_tag, standalone=standalone))


def _sections_html(page: _Page, kit: Path, css: list[str], *, hero_tag: str, standalone: bool) -> str:
    cards, sizes = _asset_cards(page, kit, css)
    texts = plan(kit, page.brand).texts
    assets = f'<section {page.sid("assets")}><h2>{page.ui("sec_assets")}</h2><p class="legend">{page.ui("assets_legend")}</p>{cards}</section>'
    return (
        _hero(page, hero_tag)
        + _story(page)
        + _candidates(page)
        + assets
        + _animation(page, kit, texts)
        + _usage(page, kit)
        + _colour_tables(page, css)
        + _typography(page, kit, css)
        + _voice(page)
        + _custom_sections(page, kit)
        + _downloads(page, kit, inline=not standalone)
        + _legal(page)
        + ("" if page.brand.book.audience == "client" else _resolver(page) + _files(page, sizes))
    )


def _footer(page: _Page) -> str:
    """The small "generated" footer: developer audience only, and only while `book.footer` is on."""
    book = page.brand.book
    if book.audience == "client" or not book.footer:
        return ""
    return f"<footer>{page.ui('footer')} v{__version__}</footer>"


def render_preview(kit: Path, brand: Brand) -> str:
    """The whole page as a string. Reads the masters, writes nothing."""
    page = _Page(brand)
    codes = brand.codes
    css: list[str] = []
    logo_asset = brand.asset_by_id("mark") or brand.assets[0]
    logo = svgtools.recolour(lockup.drawn(kit, brand, logo_asset, read_master(kit, logo_asset.path)), {})
    logo_dark = dark_version(kit, brand, logo_asset, logo)
    name_default = brand.name[brand.default_language]
    controls = f"{_language_menu(page)}{_theme_menu(page)}{_print_button(page)}"
    footer = _footer(page)
    sections = _sections(page, kit, css, hero_tag="h1", standalone=True)
    with_dev = devtab.tab_visible(brand)
    if with_dev:
        ink_light, ink_dark = _role(brand, "ink")
        css.append(f".dv-light{{color:{ink_light}}}.dv-dark{{color:{ink_dark}}}")
        sections = (
            f'{devtab.tablist(page)}<div role="tabpanel" id="panel-brand" class="tabpanel" aria-labelledby="tab-brand">'
            f"{sections}</div>{devtab.development_panel(page, kit)}{devtab.NOSCRIPT}"
        )
    body = (
        f'<a class="skip" href="#main">{page.ui("skip")}</a>'
        f'<header class="bar"><div class="bar-inner"><div class="brand">'
        f'<img class="on-light" src="{_data_uri(logo)}" alt="{escape(name_default)}">'
        f'<img class="on-dark" src="{_data_uri(logo_dark)}" alt="{escape(name_default)}">'
        f"<span>{page.ui('page_title')}</span></div>"
        f'<div class="controls">{controls}</div></div></header>'
        f'<main id="main">{sections}</main>{footer}'
    )
    body += _anim_script(body)
    script = (
        resources.files("brandforge")
        .joinpath("templates/preview.js")
        .read_text(encoding="utf-8")
        .replace("__LANGS__", json.dumps(list(codes)))
        .replace("__DEFAULT__", json.dumps(brand.default_language))
        .replace("__DEV__", json.dumps(with_dev))
    )
    base_css = resources.files("brandforge").joinpath("templates/preview.css").read_text(encoding="utf-8")
    style = _theme_css(brand) + _visibility_css(codes) + base_css + "".join(css)
    title = _text_for(UI, brand.default_language)["page_title"]
    return (
        f'<!doctype html>\n<html lang="{escape(brand.default_language)}"><head><meta charset="utf-8">'
        '<meta name="viewport" content="width=device-width, initial-scale=1">'
        '<meta name="color-scheme" content="light dark">'
        f"<title>{escape(name_default)} · {escape(title)}</title><style>{style}</style><script>{script}</script></head>"
        f"<body>{body}</body></html>\n"
    )


def render_fragment(
    kit: Path, brand: Brand, *, lang_attr: str = "lang", theme_attr: str = "data-theme"
) -> str:
    """The brand book as one `<section class="bk-book">` for another document: scoped CSS, no script, no switchers.

    The host picks the language with `[lang_attr]` and the theme with `[theme_attr]` on the root element (or the
    system preference when that attribute is absent). Text is rendered for every language.
    """
    page = _Page(brand, idp="bk-")
    inner, style = fragment_parts(kit, page, lang_attr=lang_attr, theme_attr=theme_attr)
    return (
        f'<section class="bk-book" aria-labelledby="bk-title"><style>{style}</style>{inner}'
        f"{_anim_script(inner)}</section>\n"
    )


_HTML_HEADING = re.compile(r"<(/?)h([1-6])(?=[\s>])")
_CSS_HEADING = re.compile(r"(?<![\w-])h([1-6])(?![\w-])")


def _deeper(level: str, by: int) -> str:
    return str(min(6, int(level) + by))


def fragment_parts(
    kit: Path, page: _Page, *, lang_attr: str, theme_attr: str, heading_shift: int = 0
) -> tuple[str, str]:
    """(inner HTML with the footer, scoped CSS) of the fragment; ids and in-page links carry `page.idp`.

    `heading_shift` moves every heading that many levels down (capped at h6), in the HTML and the template CSS alike.
    """
    for name in (lang_attr, theme_attr):
        if not _ATTR.match(name):
            msg = f"not an attribute name: {name!r}"
            raise ValueError(msg)
    brand = page.brand
    css: list[str] = []
    inner = _sections(page, kit, css, hero_tag="h2", standalone=False).replace(
        'href="#', f'href="#{page.idp}'
    )
    base = resources.files("brandforge").joinpath("templates/preview.css").read_text(encoding="utf-8")
    base = strip_comments(base).replace("[data-theme", f"[{theme_attr}")
    if heading_shift:
        inner = _HTML_HEADING.sub(lambda m: f"<{m.group(1)}h{_deeper(m.group(2), heading_shift)}", inner)
        base = _CSS_HEADING.sub(lambda m: f"h{_deeper(m.group(1), heading_shift)}", base)
    style = (
        _theme_css_scoped(brand, theme_attr)
        + _visibility_css_scoped(brand, lang_attr)
        + scope_css(base, FRAGMENT_ROOT)
        + scope_css("".join(css), FRAGMENT_ROOT)
    )
    return inner + _footer(page), style
