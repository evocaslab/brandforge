"""Vectors for the brand-book text modules (`booktext`, `preview_text`, `sheet`, parts of `preview`), as Python answers.

The Rust port (`crates/brandforge/tests/parity_book.rs`) must match byte for byte. Where Python raises, the vector says
`{"error": true}`. Texts are synthetic.
"""

import json

from brandforge import booktext, preview_text, sheet
from tests.animation_cases import MASTERS, _animations, _dump, _outcome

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


def book_vectors() -> str:
    document = {
        "masters": [MASTERS[0], MASTERS[1]],
        **_booktext_vectors(),
        **_ui_vectors(),
        "sheet": _sheet_vectors(),
    }
    return json.dumps(document, indent=1) + "\n"
