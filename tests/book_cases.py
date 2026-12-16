"""Vectors for the brand-book text modules (`booktext`, `preview_text`, `sheet`, parts of `preview`), as Python answers.

The Rust port (`crates/brandforge/tests/parity_book.rs`) must match byte for byte. Where Python raises, the vector says
`{"error": true}`. Texts are synthetic.
"""

# pyright: reportPrivateUsage=false
import hashlib
import json
from pathlib import Path

from brandforge import booktext, preview, preview_text, sheet
from brandforge.assets import records
from brandforge.config import AFTER_LOAD, Brand
from brandforge.folio import render_folio
from tests.animation_cases import MASTERS, _animations, _dump, _outcome
from tests.banner_cases import BRANDS, KITS, Edits, brand_of

SUFFIXES = (".md", ".MD", ".html", ".HTML", ".txt", "")

UNSAFE = (
    "",
    "plain text",
    "<script>alert(1)</script>",
    "<SCRIPT src=x>",
    "<scripted>",
    '<link rel="stylesheet" href="a.css">',
    "<iframe src=a></iframe>",
    "<object data=a>",
    "<embed src=a>",
    "<base href='x'>",
    "<meta charset=utf-8>",
    "<metadata>",
    '<img src="http://x.test/a.png">',
    "<img src='//x.test/a.png'>",
    '<img SRC = "https://x.test/a.png">',
    '<img src="local.png">',
    '<img srcset="//x.test/a.png 2x">',
    '<video poster="//x.test/p.png">',
    '<object data = "https://x.test/o">',
    '<p onclick="go()">x</p>',
    "<p\nonmouseover = 'x'>",
    "<p data-on=1>",
    "<div style=\"background:url('//x.test/a.png')\">",
    '<div style="background:url( https://x.test/a.png )">',
    '<div style="background:url(a.png)">',
    "<style>@import url(a.css);</style>",
    "<style>@importer</style>",
    '<a href="javascript:void(0)">x</a>',
    "<a href = 'JavaScript:x'>",
    '<a href="https://x.test/">fine</a>',
    "![alt](http://x.test/a.png)",
    "![alt](//x.test/a.png)",
    "![](<https://x.test/a.png>)",
    "![alt](mailto:a@b.test)",
    "![alt](a.png)",
    "![alt]( /a.png)",
    "![a](ftp://x.test/a.png) and <script>",
    "<script>\n</script><link>\n<iframe>",
)

MARKDOWN = (
    "",
    "   \n\n  ",
    "Plain paragraph.",
    "Two lines\nin one paragraph.",
    "First.\n\nSecond.\n\n\n\nThird.",
    "# Title",
    "## Title two",
    "### Title three",
    "#### Four hashes are text",
    "#NoSpace",
    "# Heading\nwith a second line",
    "#  Spaced   heading  ",
    "- one\n- two\n- three",
    "* one\n* two",
    "- one\n* two\n- three",
    "  - indented\n  - items",
    "- one\ntext\n- two",
    "1. first\n2. second\n3) third",
    "10. ten\n2) two",
    "1.no space",
    "-no space",
    "a & b < c > d",
    "Use `code` and `a < b` here.",
    "`one` `two` `` `three`",
    "**bold** and *italic* and ***both***",
    "a*b*c and a *b* c and *a*b",
    "*start* mid *end*",
    "*a*\n*b*",
    "**unclosed and *single",
    "* * *",
    "2 * 3 * 4",
    "snake_case *word*_x *y*z *é*é é*x* *x*é",
    "*line\nbreak* here",
    "*x**y*",
    "[link](https://x.test/a?b=1&c=2)",
    "[mail](mailto:a@b.test) [anchor](#top) [rel](./a/b) [up](../c) [root](/d) [bare](file.html) [dir](a/b.html)",
    "[bad](javascript:alert(1)) and [also](data:text/html,x) and [ftp](ftp://x.test)",
    "[Mixed](HTTPS://X.TEST/) [Caps](MAILTO:a@b.test)",
    "[quote](https://x.test/\"a\") [apos](https://x.test/'a')",
    "[two words](https://x.test/a b)",
    "[**bold link**](https://x.test/)",
    "[text]()",
    "[a](b",
    "- [item link](https://x.test/)\n- `code` item",
    "Line with trailing spaces   \nnext line   ",
    "para separator and\x0bvertical\x0ctab and\rcarriage\r\nwindows\x85next",
    "- a - b",
    "# Heading # Another",
    "\n\n\nLeading blank lines\n\n\n",
    "Tab\tseparated\t\ttext\n\n\tindented line",
    "Ukrainian: щастя, *радість* та `код`.\n\n- перше\n- друге",
    "<b>raw html</b> & <script>x</script>",
    "Title\n=====\n\nUnderlined heading is text.",
    "> quote\n> more",
    "   \n# After blank\n   ",
    "# One\n\n- a\n- b\n\n1. x\n2. y\n\nEnd *here*.",
    "1. one\n   continued\n2. two",
    "text\x1cfs\x1dgs\x1ers\x1funit",
)

PARAGRAPHS = (
    "",
    "   ",
    "One line.",
    "First & <second>.\n\nThird \"quoted\" and 'single'.",
    "  padded  \n\n\n  next  \n \n \n last",
    "A\n\n\n\nB",
    "A\n \t \nB",
    "Line\nbreak stays\n\nin one paragraph",
    "Ukrainian: Привіт світе.\n\nДруге.",
    "x y\n\nz",
)


def _booktext_vectors() -> dict[str, object]:
    return {
        "unsafe": [
            {"text": text, "suffix": suffix, "result": booktext.unsafe(text, suffix)}
            for text in UNSAFE
            for suffix in (".html", ".md", ".HTML")
        ],
        "markdown": [{"text": text, "result": booktext.markdown(text)} for text in MARKDOWN],
        "render": [
            {"text": text, "suffix": suffix, "result": booktext.render(text, suffix)}
            for text in MARKDOWN[:12]
            for suffix in SUFFIXES
        ],
        "paragraphs": [{"text": text, "result": booktext.paragraphs(text)} for text in PARAGRAPHS],
    }


def _ui_vectors() -> dict[str, object]:
    return {
        "ui": {code: dict(table) for code, table in preview_text.UI.items()},
        "samples": dict(preview_text.SAMPLES),
    }


def _sheet_vectors() -> list[dict[str, object]]:
    cases: list[dict[str, object]] = []
    animations = _animations()
    # A spread of the declared animations (one in three), each with its loop flag both ways.
    for position, built in enumerate(animations):
        if position % 3:
            continue
        for repeat in (False, True):
            declared = built.model_copy(update={"loop": repeat})
            for count in (0, 1, 2, 5):
                master = 1 if count != 5 else 0
                cases.append(
                    {
                        "animation": _dump(declared),
                        "master": master,
                        "count": count,
                        "id": f"asset-{position}",
                        "times": _outcome(
                            lambda d=declared, c=count: [repr(t) for t in sheet.frame_times(d, c)]
                        ),
                        "page": _outcome(
                            lambda d=declared, c=count, m=master: sheet.page(f"a{m}&<{c}>", MASTERS[m], d, c)
                        ),
                    }
                )
    return cases


_BANNED = (
    "  banned:        # per language; `use` is the replacement to suggest\n"
    "    en:\n"
    "      - {word: utilize, use: use}\n"
    "      - {word: leverage, use: use}\n"
    "      - {word: synergy}\n"
    "    uk:\n"
    "      - {word: юзати, use: використовувати}\n"
)
PAGE_BRANDS: dict[str, tuple[str, Edits]] = {
    **{name: BRANDS[name] for name in ("sample", "own", "sample-uk", "sample-escape", "sample-no-ink")},
    "sample-client": ("sample", (("  footer: true\n", "  footer: true\n  audience: client\n"),)),
    "sample-footer-off": ("sample", (("  footer: true\n", "  footer: false\n"),)),
    "sample-no-banned": ("sample", ((_BANNED, ""), ("  spellings: [Example Co]", "  spellings: []"))),
    "sample-escape-voice": (
        "sample",
        (
            ("  spellings: [Example Co]", "  spellings: ['A <b> & \"c\"']"),
            ("{word: synergy}", "{word: 'a<b', use: 'x&y'}"),
        ),
    ),
}
TILE_THEMES = ("light", "dark")
HTML_SAMPLE = (
    '<section><h2>One</h2><div class="scroll" tabindex="0" role="region" aria-label="x">t</div>'
    '<h3>Two</h3><div class="scroll" tabindex="0" role="region" aria-label="">u</div>'
    '<div class="scroll" tabindex="0" role="region" aria-label="y">v</div><h4>no</h4></section>'
)


def _page_outputs(kit: Path, brand: Brand, idp: str) -> dict[str, object]:
    page = preview._Page(brand, idp)
    css = ["x{}", ".cv-0F766E{background:#0F766E}"]
    colour = preview._colour_tables(page, css)
    voice = preview._voice(page)
    candidates = preview._candidates(page)
    tile_css: list[str] = ["a{}"]
    names = preview._tiles(
        tile_css, "k", "<svg fill='currentColor'/>", "<svg stroke='currentColor'/>", ("#112233", "#AABBCC")
    )
    labels: list[dict[str, object]] = []
    for record in records(brand):
        asset = brand.asset_by_id(record.id.removesuffix("-dark").removesuffix("-mono"))
        if asset is not None:
            labels.append(
                {"asset": asset.id, "form": record.form, "out": preview._label_of(brand, asset, record)}
            )
    return {
        "ui": [page.ui(key) for key in ("theme", "light", "print", "scroll_label", "footer")],
        "loc": page.loc(brand.name),
        "sid": page.sid("x"),
        "theme_menu": preview._theme_menu(page),
        "language_menu": preview._language_menu(page),
        "print_button": preview._print_button(page),
        "tile_rows": [preview._tile_row(page, theme, "i0l") for theme in TILE_THEMES],
        "tiles": {"names": list(names), "css": tile_css},
        "card": preview._card("<b>t</b>", "meta", "<p>rows</p>", "<i>note</i>"),
        "labels": labels,
        "colour_tables": colour,
        "colour_css": css,
        "story": preview._story(page),
        "candidates": candidates,
        "legal": preview._legal(page),
        "voice": voice,
        "hero": [preview._hero(page, tag) for tag in ("h1", "h2")],
        "footer": preview._footer(page),
        "custom_sections": _outcome(lambda: preview._custom_sections(page, kit)),
        "name_regions": preview._name_regions(page, HTML_SAMPLE + candidates),
        "theme_css": preview._theme_css(brand),
        "theme_css_scoped": [
            preview._theme_css_scoped(brand, attr) for attr in ("data-theme", "data-bs-theme")
        ],
        "visibility_css": preview._visibility_css(brand.codes),
        "visibility_css_scoped": [
            preview._visibility_css_scoped(brand, attr) for attr in ("lang", "data-lang")
        ],
    }


COLOUR_KEYS = frozenset({"colour_tables", "colour_css"})
SECTION_KEYS = frozenset(
    {
        "story",
        "candidates",
        "legal",
        "voice",
        "hero",
        "footer",
        "custom_sections",
        "name_regions",
    }
)


def page_vectors() -> dict[str, str]:
    """File name under tests/data/parity/ -> text; two files keep each under the large-file hook's 500 KB."""
    page_brands = {
        name: {"kit": kit, "edits": [list(edit) for edit in edits]}
        for name, (kit, edits) in PAGE_BRANDS.items()
    }
    chrome: list[dict[str, object]] = []
    sections: list[dict[str, object]] = []
    colours: list[dict[str, object]] = []
    for name, spec in PAGE_BRANDS.items():
        kit, brand = brand_of(spec)
        for idp in ("", "bk-"):
            row = _page_outputs(kit, brand, idp)
            head = {"brand": name, "idp": idp}
            if idp == "" or name == "sample":
                colours.append({**head, **{k: v for k, v in row.items() if k in COLOUR_KEYS}})
            if idp == "":
                chrome.append({**head, **{k: v for k, v in row.items() if k not in SECTION_KEYS}})
            sections.append({**head, **{k: v for k, v in row.items() if k in SECTION_KEYS or k == "sid"}})
    base = {"kits": KITS, "brands": page_brands}
    chrome_doc = {
        **base,
        "icons": {name: preview.ICONS[name] for name in preview.ICONS},
        "mode_icons": preview.MODE_ICONS,
        "data_uri": [[svg, preview._data_uri(svg)] for svg in ("", "<svg/>", "é<svg fill='currentColor'/>")],
        "adapt": [
            [svg, preview._adapt(svg, "#123456")] for svg in ("", "a currentColor b currentColor", "none")
        ],
        "outputs": chrome,
    }
    return {
        "book-page.json": json.dumps(chrome_doc, indent=1) + "\n",
        "book-sections.json": json.dumps({**base, "outputs": sections}, indent=1) + "\n",
        "book-colours.json": json.dumps({**base, "outputs": colours}, indent=1) + "\n",
    }


def _digest(text: str | bytes) -> list[object]:
    data = text.encode("utf-8") if isinstance(text, str) else text
    return [len(data), hashlib.sha256(data).hexdigest()]


def _render_outputs(kit: Path, brand: Brand) -> dict[str, object]:
    """Length and SHA-256 of the whole page, the fragment and every folio file (page folder `/page`, off the kit)."""
    folio = render_folio(kit, brand, Path("/page"), "brand")
    return {
        "page": _digest(preview.render_preview(kit, brand)),
        "fragment": _digest(preview.render_fragment(kit, brand)),
        "fragment_attrs": _digest(
            preview.render_fragment(kit, brand, lang_attr="data-l", theme_attr="class")
        ),
        "folio": {rel: _digest(data) for rel, data in folio.files.items()},
        "notes": folio.notes,
    }


def render_vectors() -> str:
    """Whole-page outputs by digest (the pages are too large to keep as text); `parity_book_render.rs` matches them."""
    page_brands = {
        name: {"kit": kit, "edits": [list(edit) for edit in edits]}
        for name, (kit, edits) in PAGE_BRANDS.items()
    }
    outputs: list[dict[str, object]] = []
    for name, spec in PAGE_BRANDS.items():
        kit, brand = brand_of(spec)
        for hook in AFTER_LOAD:  # what `load_brand` adds to `parse_brand`: the family font folders
            hook(kit, brand)
        outputs.append({"brand": name, **_render_outputs(kit, brand)})
    return json.dumps({"kits": KITS, "brands": page_brands, "outputs": outputs}, indent=1) + "\n"


def book_vectors() -> str:
    document = {
        "masters": [MASTERS[0], MASTERS[1]],
        **_booktext_vectors(),
        **_ui_vectors(),
        "sheet": _sheet_vectors(),
    }
    return json.dumps(document, indent=1) + "\n"
