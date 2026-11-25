"""The brand book's "Explorations" tab: items with status, variants side by side on light and dark, comments.

Everything is data from `brand.yaml` (`development:`); the page stays one static file. Variants use the same
building blocks as the asset cells (`read_master`, `dark_version`, `svgtools.recolour`, data-URI `<img>`s), so an
animated SVG plays inside its image and keeps its own `prefers-reduced-motion` guard.
"""

import base64
from html import escape
from pathlib import Path
from typing import Protocol

from . import svgtools
from .build import dark_version, read_master
from .config import DEV_KINDS, DEV_STATUSES, Asset, Brand, DevComment, DevItem, DevVariant
from .preview_text import UI

STATUS_MARKS = {"idea": "?", "exploring": "…", "candidate": "◇", "chosen": "✓", "rejected": "✗"}


class PageLike(Protocol):
    @property
    def brand(self) -> Brand: ...
    @property
    def codes(self) -> tuple[str, ...]: ...
    def ui(self, key: str) -> str: ...
    def loc(self, texts: dict[str, str]) -> str: ...


def tab_visible(brand: Brand) -> bool:
    """The tab exists when `development:` does, and a client book shows it only on request."""
    if brand.development is None:
        return False
    return brand.book.audience != "client" or brand.book.show_development


def plain(page: PageLike, key: str) -> str:
    """An interface string in the default language, escaped, for an attribute (which cannot hold the language spans)."""
    table = (
        UI.get(page.brand.default_language) or UI.get(page.brand.default_language.split("-")[0]) or UI["en"]
    )
    return escape(table[key])


def label(page: PageLike, key: str) -> str:
    """The tab or section name: `book.development_label` per language when the kit sets it, else the interface string."""
    custom = page.brand.book.development_label
    if not custom:
        return page.ui(key)
    return page.loc({code: custom.get(code) or _default(code, key) for code in page.codes})


def _default(code: str, key: str) -> str:
    return (UI.get(code) or UI.get(code.split("-", maxsplit=1)[0]) or UI["en"])[key]


def _data_uri(svg: str) -> str:
    return "data:image/svg+xml;base64," + base64.b64encode(svg.encode()).decode()


def tablist(page: PageLike) -> str:
    """The two tabs. Without script the stylesheet in `<noscript>` shows both panels and hides the tablist."""
    return (
        f'<div class="tabs" role="tablist" aria-label="{plain(page, "tabs_label")}">'
        f'<button type="button" role="tab" id="tab-brand" class="tab" data-tab="brand" aria-controls="panel-brand" '
        f'aria-selected="true" tabindex="0">{page.ui("tab_brand")}</button>'
        f'<button type="button" role="tab" id="tab-dev" class="tab" data-tab="dev" aria-controls="panel-dev" '
        f'aria-selected="false" tabindex="-1">{label(page, "tab_dev")}</button></div>'
    )


NOSCRIPT = (
    "<noscript><style>#panel-dev{display:block!important}.tabs{display:none!important}</style></noscript>"
)


def _panel(variant: DevVariant, theme: str, light: str, dark: str) -> str:
    """One variant on one background: the SVG, the swatches, or the text."""
    if variant.path is not None:
        source = light if theme == "light" else dark
        body = f'<img src="{_data_uri(source)}" alt="{escape(variant.label)}">'
    elif variant.colours is not None:
        body = '<ul class="dv-swatches">' + "".join(
            f'<li><span class="dv-sw" style="background:{escape(hex_)}"></span><code>{escape(name)}</code> {escape(hex_.upper())}</li>'
            for name, hex_ in variant.colours.items()
        )
        body += "</ul>"
    else:
        body = f'<p class="dv-sample">{escape(variant.text or "")}</p>'
    return f'<div class="dv-panel dv-{theme}">{body}</div>'


def _variant(page: PageLike, kit: Path, item: DevItem, variant: DevVariant) -> str:
    light = dark = ""
    if variant.path is not None:
        master = read_master(kit, variant.path)
        light = svgtools.recolour(master, {})
        dark = dark_version(kit, page.brand, Asset(id="dev-variant", form="still", path=variant.path), light)
    picked = item.pick == variant.id
    badge = f' <span class="badge" data-mark="✓">{page.ui("picked")}</span>' if picked else ""
    panels = "".join(
        f'<div><p class="row-title">{page.ui("on_light" if theme == "light" else "on_dark")}</p>'
        f"{_panel(variant, theme, light, dark)}</div>"
        for theme in ("light", "dark")
    )
    classes = "dv-variant" + (" is-picked" if picked else "")
    animated = " data-animated" if variant.path is not None and svgtools.is_animated(light) else ""
    return (
        f'<figure class="{classes}" data-variant="{escape(variant.id)}"{animated}>'
        f'<div class="dv-pair">{panels}</div>'
        f"<figcaption><strong>{escape(variant.label)}</strong>{badge}"
        f'<span class="meta">{escape(variant.author)} · <time datetime="{escape(variant.date)}">{escape(variant.date)}</time></span>'
        f"</figcaption></figure>"
    )


def _comment(page: PageLike, item: DevItem, index: int, comment: DevComment) -> str:
    text = page.loc(comment.text) if isinstance(comment.text, dict) else escape(comment.text)
    reply = ""
    if comment.reply_to is not None:
        target = next((i for i, c in enumerate(item.comments) if c.id == comment.reply_to), None)
        if target is not None:
            reply = f' · <a href="#dc-{escape(item.id)}-{target}">{page.ui("reply_to")} {escape(item.comments[target].author)}</a>'
    return (
        f'<li id="dc-{escape(item.id)}-{index}" class="dv-comment{" is-reply" if comment.reply_to else ""}">'
        f'<p class="meta"><strong>{escape(comment.author)}</strong> · '
        f'<time datetime="{escape(comment.date)}">{escape(comment.date)}</time>{reply}</p>'
        f'<p class="dv-text">{text}</p></li>'
    )


def _item(page: PageLike, kit: Path, item: DevItem) -> str:
    uid = f"dv-{escape(item.id)}"
    became = ""
    if item.became is not None:
        asset = page.brand.asset_by_id(item.became)
        name = page.loc(asset.label or page.brand.name) if asset else escape(item.became)
        became = f'<p class="meta">{page.ui("became")}: {name} (<code>{escape(item.became)}</code>)</p>'
    variants = "".join(_variant(page, kit, item, v) for v in item.variants)
    variants_html = (
        f'<div class="dv-variants" role="group" aria-labelledby="{uid}-v">{variants}</div>'
        if variants
        else f'<p class="meta">{page.ui("no_variants")}</p>'
    )
    comments = "".join(_comment(page, item, i, c) for i, c in enumerate(item.comments))
    comments_html = (
        f'<ol class="dv-comments" aria-labelledby="{uid}-c">{comments}</ol>'
        if comments
        else f'<p class="meta">{page.ui("no_comments")}</p>'
    )
    return (
        f'<article class="dv-item" id="{uid}" data-kind="{escape(item.kind)}" data-status="{escape(item.status)}" '
        f'aria-labelledby="{uid}-t"><h4 id="{uid}-t">{page.loc(item.title)}</h4>'
        f'<p class="meta"><span class="badge" data-mark="{STATUS_MARKS[item.status]}">{page.ui("status_" + item.status)}</span> '
        f'<span class="badge">{page.ui("kind_" + item.kind)}</span></p>{became}'
        f'<h5 id="{uid}-v">{page.ui("variants")} ({len(item.variants)})</h5>{variants_html}'
        f'<h5 id="{uid}-c">{page.ui("comments")} ({len(item.comments)})</h5>{comments_html}</article>'
    )


def _chips(page: PageLike, group: str, values: list[str]) -> str:
    chips = "".join(
        f'<button type="button" class="chip" aria-pressed="false" data-filter="{group}" data-value="{value}">'
        f"{page.ui(group + '_' + value)}</button>"
        for value in values
    )
    return f'<div class="dv-chips" role="group" aria-label="{plain(page, "filter_" + group)}">{chips}</div>'


def development_panel(page: PageLike, kit: Path) -> str:
    """The whole tab panel: legend, filters, items grouped by status."""
    development = page.brand.development
    if development is None:
        return ""
    items = development.items
    kinds = [k for k in DEV_KINDS if any(i.kind == k for i in items)]
    statuses = [s for s in DEV_STATUSES if any(i.status == s for i in items)]
    groups: list[str] = []
    for status in statuses:
        members = [i for i in items if i.status == status]
        groups.append(
            f'<section class="dv-group" data-status="{status}"><h3>{page.ui("status_" + status)} '
            f'(<span class="dv-count">{len(members)}</span>)</h3>'
            f"{''.join(_item(page, kit, i) for i in members)}</section>"
        )
    filters = (
        '<div class="dv-filter" hidden>'
        f'<p class="meta">{page.ui("filter_kind")}</p>{_chips(page, "kind", kinds)}'
        f'<p class="meta">{page.ui("filter_status")}</p>{_chips(page, "status", statuses)}'
        f'<p class="meta" role="status"><span class="dv-n">{len(items)}</span> / {len(items)} {page.ui("shown")}</p>'
        "</div>"
    )
    return (
        '<div role="tabpanel" id="panel-dev" class="tabpanel" aria-labelledby="tab-dev">'
        f'<section id="dev"><h2>{label(page, "sec_dev")}</h2><p class="legend">{page.ui("dev_legend")}</p>'
        f"{filters}{''.join(groups)}</section></div>"
    )
