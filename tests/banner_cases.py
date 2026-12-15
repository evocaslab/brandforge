"""Vectors for `fonts`, `banner` and `lockup`: what Python answers, for the Rust port to match byte for byte.

Brands are the golden sample kit and the repo's own kit, plus small text edits of the sample (`BRANDS`), so a vector
names a brand and the Rust test rebuilds it the same way. Floats go in and out as JSON numbers, which round-trip.
"""

import html
import json
from collections.abc import Callable
from dataclasses import asdict
from pathlib import Path

from brandforge import banner, fonts, lockup
from brandforge.banner import Face
from brandforge.config import Brand, FontFile, parse_brand

ROOT = Path(__file__).parent.parent
KITS = {"sample": "tests/golden/sample-kit", "own": "brand"}

type Edits = tuple[tuple[str, str], ...]

_INK = (("  ink:        {", "  body-ink:   {"), ("{fg: ink,", "{fg: body-ink,"))
BRANDS: dict[str, tuple[str, Edits]] = {
    "sample": ("sample", ()),
    "own": ("own", ()),
    "sample-uk": ("sample", (("default_language: en", "default_language: uk"),)),
    "sample-no-font": (
        "sample",
        (
            ("fonts/inter-regular-subset.woff2", "fonts/gone-a.woff2"),
            ("fonts/inter-semibold-subset.woff2", "fonts/gone-b.woff2"),
        ),
    ),
    "sample-regular-only": ("sample", (("fonts/inter-semibold-subset.woff2", "fonts/gone.woff2"),)),
    "sample-no-ink": ("sample", _INK),
    "sample-first-role": ("sample", (*_INK, ("kind: text,", "kind: large-text,"))),
    "sample-long": (
        "sample",
        (
            (
                "  en: Example Co\n",
                "  en: Example Company of Plain Tools and Services for Plain Work International\n",
            ),
            (
                "  en: Plain tools for plain work.\n",
                "  en: Plain tools for plain work, made by people who like plain tools and plain work.\n",
            ),
        ),
    ),
    "sample-escape": ("sample", (("  en: Example Co\n", "  en: 'Example & \"Co\" <1> it''s'\n"),)),
    "sample-required": (
        "sample",
        (("    family: Inter\n", '    family: Inter\n    required_chars: "ab"\n'),),
    ),
}
LICENSES = (
    "OFL-1.1",
    "SIL OFL 1.1",
    "  sil-ofl",
    "MIT",
    "ofl",
    "SIL  \tOFL",
    "silofl",
    "sil",
    "Apache OFL",
    "SIL-OFL",
)
for _index, _license in enumerate(LICENSES):
    BRANDS[f"sample-license-{_index}"] = (
        "sample",
        (("    license: OFL-1.1\n", f"    license: {json.dumps(_license)}\n"),),
    )

FACE_FILES = (
    "tests/golden/sample-kit/fonts/inter-regular-subset.woff2",
    "tests/golden/sample-kit/fonts/inter-semibold-subset.woff2",
    "brand/fonts/Inter-latin-400.woff2",
    "brand/fonts/Inter-latin-700.woff2",
    "brand/fonts/Inter-cyrillic-400.woff2",
    "brand/fonts/Inter-cyrillic-700.woff2",
    "README.md",
    "brand/fonts/OFL-Inter.txt",
    "does/not/exist.woff2",
)
FULL_ALPHABET = (
    "tests/golden/sample-kit/fonts/inter-semibold-subset.woff2",
    "brand/fonts/Inter-latin-700.woff2",
)
PROBE = "AZaz09 .,:;!?-–—’'\"&@#%()[]ÀÉÑÜçÿ×ЇїҐґЄєІіЖжЩщЬьЮюЯя№中☃́ "
TEXTS = (
    "Example Co",
    "Plain tools for plain work.",
    "AVATAR To Wa Ty Yo LT P. F, r. v.",
    "Прості інструменти ЇжакЄ ґанок",
    "ÀÉÑÜçÿ àéñü Åå ŠšŽž",
    "fi fl ffi 1/2 +−× 100%",
    "Z☃Z",
    "",
    " ",
)
SIZES = (48, 22, 12.7, 75.6)
PLACES = ((0, 0), (120.0, 58.0), (3.3, 41.77), (-12.5, 1000.125))


def brand_of(spec: tuple[str, Edits]) -> tuple[Path, Brand]:
    kit_id, edits = spec
    kit = ROOT / KITS[kit_id]
    text = (kit / "brand.yaml").read_text(encoding="utf-8")
    for old, new in edits:
        assert old in text, old
        text = text.replace(old, new)
    return kit, parse_brand(text, kit / "brand.yaml")


def _rel(path: Path | None) -> str | None:
    return None if path is None else str(path.resolve().relative_to(ROOT.resolve()))


def _face(rel: str) -> Face | None:
    try:
        return Face(ROOT / rel)
    except Exception:  # noqa: BLE001  # any parser error means "no face", as in `banner._face`
        return None


def _face_vector(rel: str) -> dict[str, object]:
    face = _face(rel)
    if face is None:
        return {"file": rel, "face": False}
    texts = [*TEXTS, *([fonts.DEFAULT_REQUIRED_CHARS] if rel in FULL_ALPHABET else [])]
    return {
        "file": rel,
        "face": True,
        "upm": face.upm,
        "cap_height": face.cap_height,
        "has": "".join(c for c in PROBE if face.has(c)),
        "missing": [[text, face.missing(text)] for text in (*texts, PROBE)],
        "widths": [[text, size, face.width(text, size)] for text in texts for size in SIZES[:2]],
        "paths": [
            {"text": text, "size": size, "x": x, "baseline": base, "path": face.path(text, size, x, base)}
            for text in texts[:6]
            for size, (x, base) in zip(SIZES, PLACES, strict=True)
            if (rel.endswith("-700.woff2") or "semibold" in rel or size == SIZES[0])
            and (size in SIZES[:2] or len(text) < 12)
        ]
        + [
            {"text": text, "size": SIZES[0], "x": 0, "baseline": 0, "path": face.path(text, SIZES[0], 0, 0)}
            for text in ("", " ")
        ],
    }


def _marks(kit_id: str) -> dict[str, tuple[str | None, str | None]]:
    kit = ROOT / KITS[kit_id]
    light, dark = (
        ("masters/mark.svg", "generated/mark-dark.svg") if kit_id == "sample" else ("logo-mark.svg",) * 2
    )
    marks = ((kit / light).read_text(encoding="utf-8"), (kit / dark).read_text(encoding="utf-8"))
    return {"both": marks, "none": (None, None), "light-only": (marks[0], None)}


def _outcome(call: Callable[[], object]) -> dict[str, object]:
    try:
        return {"ok": call()}
    except Exception as error:  # noqa: BLE001  # the vector records that Python refused, not why
        return {"error": type(error).__name__}


def _banner_vectors() -> list[dict[str, object]]:
    out: list[dict[str, object]] = []
    for brand_id, spec in BRANDS.items():
        if brand_id.startswith("sample-license") or brand_id == "sample-required":
            continue
        kit, brand = brand_of(spec)
        for marks_id, (light, dark) in _marks(spec[0]).items():
            if (marks_id == "light-only" and brand_id != "sample") or (
                marks_id == "none" and brand_id not in {"sample", "own"}
            ):
                continue
            rendered = banner.render(kit, brand, light, dark)
            out.append(
                {
                    "brand": brand_id,
                    "marks": marks_id,
                    "result": None
                    if rendered is None
                    else {
                        "texts": [[path, text] for path, text in rendered.texts.items()],
                        "cards": [asdict(card) for card in rendered.cards],
                    },
                }
            )
    return out


def _brand_vectors() -> list[dict[str, object]]:
    out: list[dict[str, object]] = []
    for brand_id, spec in BRANDS.items():
        kit, brand = brand_of(spec)
        role = banner.text_role(brand)
        out.append(
            {
                "brand": brand_id,
                "role": role,
                "colours": [banner.text_colour(brand, "light"), banner.text_colour(brand, "dark")],
                "contrast": [asdict(row) for row in banner.contrast_rows(kit, brand)],
                "font_files": [
                    [weight, [_rel(path) for path in banner.font_files(kit, brand, weight)]]
                    for weight in (100, 400, 500, 600, 700, 900)
                ],
                "font_file": _rel(banner.font_file(kit, brand)),
                "families": [
                    [name, font.family, fonts.required_for(brand, font), fonts.is_ofl(font)]
                    for name, font in brand.fonts.items()
                ],
                "embedded": list(fonts.embedded_size(kit, brand)),
                "files": [[name, file.path] for name, _font, file in fonts.font_files(brand)],
            }
        )
    return out


MASTER = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 64" aria-label="Example Co">'
    "<title>Example Co</title><style>@media (prefers-color-scheme: dark) { .t { fill: #E6F0EE; } }</style>"
    '<circle cx="32" cy="32" r="20" fill="#0F766E"/>'
    '<text x="64" y="40" fill="#10231F" class="t" font-family="Inter, sans-serif" font-size="24" '
    'font-weight="600">Example Co</text></svg>'
)


def _wrap(*texts: str, root: str = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 64">') -> str:
    return root + "".join(texts) + "</svg>"


def _text(body: str, attrs: str = 'x="10" y="30" font-size="24"') -> str:
    return f"<text {attrs}>{body}</text>"


LOCKUPS: tuple[tuple[str, str], ...] = (
    ("sample", MASTER),
    ("sample", MASTER.replace(">Example Co</text>", ">Example 中</text>")),
    ("sample", MASTER.replace(">Example Co</text>", "><tspan>Example Co</tspan></text>")),
    *(
        ("sample", MASTER.replace(".t { fill", f"{selector}{{fill"))
        for selector in (
            "text.t",
            "text#name",
            "svg text:hover",
            "g > text[class]",
            "text .x",
            "tspan{",
            "a-text {",
        )
    ),
    ("sample", MASTER.replace(".t { fill", ".text-x { fill").replace(".t {", ".t {")),
    ("sample", MASTER.replace(".t { fill: #E6F0EE; }", ".t { font-size: 3px; }")),
    ("sample", MASTER.replace("<style>", '<style type="x">letter-spacing: 1px;</style><style>')),
    ("sample-no-font", MASTER),
    ("sample-regular-only", MASTER),
    ("sample", _wrap(_text("Example Co", 'x="100" y="30" font-size="24" text-anchor="middle"'))),
    ("sample", _wrap(_text("Example Co", 'x="200px" y="30px" font-size="24px" text-anchor="end"'))),
    ("sample", _wrap(_text("Example Co", 'x=".5" y="+3." font-size=".5e1"'))),
    ("sample", _wrap(_text("Example Co", 'x="10" y="30" font-size="24" text-anchor="center"'))),
    ("sample", _wrap(_text("Example Co", 'x="10" y="30" font-size="24" font-weight="bold"'))),
    ("sample", _wrap(_text("Example Co", 'x="10" y="30" font-size="24" font-weight="400"'))),
    ("sample", _wrap(_text("Example Co", 'x="10" y="30" font-size="24" font-weight="700"'))),
    ("sample", _wrap(_text("Example Co", 'x="10" y="30" font-size="24" font-weight="semi"'))),
    (
        "sample",
        _wrap(_text("Example Co", 'x="10" y="30" font-size="24" font-weight="99999999999999999999999"')),
    ),
    ("sample", _wrap(_text("Example Co", 'x="10" y="30"'))),
    ("sample", _wrap(_text("Example Co", 'x="abc" y="30" font-size="24"'))),
    ("sample", _wrap(_text("Example Co", 'y="30" font-size="1e3"'))),
    ("sample", _wrap(_text("Example Co", 'font-size="24"'))),
    *(
        ("sample", _wrap(_text("Example Co", f'x="10" y="30" font-size="24" {attr}="1"')))
        for attr in (
            "style",
            "letter-spacing",
            "word-spacing",
            "textLength",
            "dx",
            "dy",
            "rotate",
            "dominant-baseline",
            "alignment-baseline",
            "writing-mode",
            "direction",
        )
    ),
    ("sample", _wrap(_text("Example Co", 'x="10" y="30" font-size="24" dy="1" rotate="2" style="a"'))),
    ("sample", _wrap(_text("Example &amp; Co &#169; &#x41;&lt;&gt;&quot;&apos;&nbsp;x"))),
    ("sample", _wrap(_text("&amp&lt&gt&quot&copy&reg&nbsp A &ampfoo &nosuch; &amp;amp;"))),
    (
        "sample",
        _wrap(_text("&#0; &#x80; &#150; &#xD800; &#1114112; &#128512; &#x1; &#xB; &#13; &#xFFFE; &#65")),
    ),
    ("sample", _wrap(_text("a &#; &#x; & &; &&amp; &# &#xZ; 5 &lt"))),
    ("sample", _wrap(_text("Two\n   lines\t\tand    gaps  "))),
    ("sample", _wrap(_text("\x1cOdd\x1fspaces\x85here"))),
    ("sample", _wrap(_text("   "))),
    ("sample", _wrap('<text x="1" y="2" font-size="10"/>')),
    ("sample", _wrap('<text x="1" y="2" font-size="10"></text>', _text("Example Co"))),
    ("sample", _wrap(_text("One"), _text("Two", 'x="60" y="30" font-size="12" fill="#10231F"'))),
    (
        "sample",
        _wrap(
            _text(
                "Example Co",
                'x="10" y="30" font-size="24" fill="#10231F" class=\'t u\' opacity="0.5" id="n" '
                'data-q=\'say "hi"\' font-family="Inter" xml:space="preserve" fill="#000"',
            )
        ),
    ),
    ("sample", _wrap(_text("Example Co"), root='<svg viewBox="0 0 1 1" role="presentation">')),
    ("sample", _wrap(_text("Example Co"), root='<svg viewBox="0 0 1 1" aria-label="Named">')),
    ("sample", _wrap("<title>Own</title>", _text("Example Co"))),
    ("sample", _wrap(_text("A & B <i>"), root="<svg>")),
    ("sample", _text("Example Co")),
    ("sample", '<svg><g font-size="3">' + _text("Example Co") + "</g></svg>"),
    ("sample", '<svg letter-spacing="1">' + _text("Example Co") + "</svg>"),
    ("sample", '<svg text-anchor ="end">' + _text("Example Co") + "</svg>"),
    ("sample", "<svg><text\nx='1'\ny='2'\nfont-size='9'\n>\nA\nB\n</text ></svg>"),
    ("sample", "<svg><text x='1' font-size='9'>a</text><text>b</text></svg>"),
    ("sample", "<svg><rect/></svg>"),
    ("sample", ""),
    ("own", _wrap(_text("Привіт Example", 'x="10" y="30" font-size="24" font-weight="700"'))),
    ("own", _wrap(_text("Hi Привіт Hi ґЄ", 'x="10" y="30" font-size="24" text-anchor="middle"'))),
    ("own", _wrap(_text("Привіт", 'x="10" y="30" font-size="24" font-weight="400"'))),
    ("own", (ROOT / "brand" / "logo-full.svg").read_text(encoding="utf-8")),
    ("own", (ROOT / "brand" / "logo-full-en.svg").read_text(encoding="utf-8")),
    ("sample-uk", _wrap(_text("Приклад Ко"))),
)

UNESCAPES = (
    "plain",
    "&amp; &lt; &gt; &quot; &apos; &nbsp;",
    "&amp &lt &gt &quot &copy &reg &nbsp",
    "&ampfoo &ltx &copyx; &amp;amp;",
    "&#65; &#x41; &#X41; &#65 &#x41",
    "&#0; &#13; &#128; &#x80; &#150; &#159; &#160; &#xD800; &#xDFFF; &#1114111; &#1114112; &#99999999999999999999;",
    "&#1; &#8; &#11; &#14; &#31; &#127; &#xFDD0; &#xFDEF; &#xFFFE; &#xFFFF; &#x1FFFE; &#x10FFFF;",
    "& && &; &# &#; &#x; &#xg; &#12x &unknown; &unknown",
    "&mdash; &ndash; &hellip; &lsquo;&rsquo; &ldquo;&rdquo; &trade; &bull; &euro; &copy; &reg; &shy;",
    "&deg;&plusmn;&sect;&para;&cent;&pound;&yen;&laquo;&raquo;&middot;&times;",
    "&Amp; &AMP; &LT;",
    "a&b&c&amp;&amp",
    "Привіт &amp; їжак &#1111;",
)


def _lockup_vectors() -> list[dict[str, object]]:
    out: list[dict[str, object]] = []
    for brand_id, svg in LOCKUPS:
        kit, brand = brand_of(BRANDS[brand_id])
        result = lockup.outline(kit, brand, svg)
        out.append(
            {"brand": brand_id, "svg": svg, "has_text": lockup.has_text(svg), "outline": asdict(result)}
        )
    return out


def _asset_vectors() -> list[dict[str, object]]:
    out: list[dict[str, object]] = []
    for brand_id in ("own", "sample", "sample-no-font"):
        kit, brand = brand_of(BRANDS[brand_id])
        for asset in brand.assets:
            master = (kit / asset.path).read_text(encoding="utf-8")
            out.append(
                {
                    "brand": brand_id,
                    "asset": asset.id,
                    "of_asset": [[rel, asdict(result)] for rel, result in lockup.of_asset(kit, brand, asset)],
                    "drawn": lockup.drawn(kit, brand, asset, master),
                }
            )
    return out


NUMS = (
    0,
    -0.0,
    0.004,
    0.005,
    0.006,
    1.005,
    -0.004,
    -0.006,
    12.5,
    -12.5,
    100.0,
    3.14159,
    0.1 + 0.2,
    1e6,
    123456.789,
    -1e-9,
    0.994,
    0.995,
    9.995,
    10.0,
    1.50,
    2.675,
    -0.5,
    58,
    41.77,
)
WEIGHTS: tuple[int | str, ...] = (
    400,
    600,
    700,
    1,
    1000,
    "400",
    "100 900",
    "600 600",
    "700 900",
    "100 500",
    "300",
    "200 300",
)
RANGES = (
    "U+0000-00FF, U+0131",
    "U+4??",
    "U+26",
    "u+41",
    "U+1F??-1F",
    " U+41 ,U+42-43",
    "U+41 - 43",
    "U+",
    "U+zz",
    "U+41-",
    "U+0?-9",
    "U+0301, U+0400-045F, U+0490-0491, U+04B0-04B1, U+2116",
    "U+0-10FFFF",
    "",
    "U+110000",
    "U+?",
    "U+AB??",
    "xx41",
)
MISSING = (
    ("tests/golden/sample-kit/fonts/inter-semibold-subset.woff2", fonts.DEFAULT_REQUIRED_CHARS, None),
    ("tests/golden/sample-kit/fonts/inter-semibold-subset.woff2", fonts.DEFAULT_REQUIRED_CHARS + "中☃", ""),
    ("tests/golden/sample-kit/fonts/inter-regular-subset.woff2", "ааbb aab ЇїҐґ中中", None),
    ("brand/fonts/Inter-latin-700.woff2", fonts.DEFAULT_REQUIRED_CHARS, None),
    ("brand/fonts/Inter-latin-700.woff2", fonts.DEFAULT_REQUIRED_CHARS, "U+0000-00FF"),
    ("brand/fonts/Inter-cyrillic-700.woff2", fonts.DEFAULT_REQUIRED_CHARS, None),
    ("brand/fonts/Inter-cyrillic-700.woff2", fonts.DEFAULT_REQUIRED_CHARS, "U+0301, U+0400-045F"),
    ("brand/fonts/Inter-cyrillic-700.woff2", "АБВ", "U+04??"),
    ("brand/fonts/Inter-cyrillic-700.woff2", "", None),
    ("README.md", "abc", None),
    ("does/not/exist.woff2", "abc", None),
)
LOCATES = (
    ("fonts/a.woff2", ()),
    ("./fonts/../fonts/a.woff2", ()),
    ("fonts/inter-semibold-subset.woff2", ()),
    ("../outside.woff2", ()),
    ("fonts/../../x", ()),
    ("/etc/passwd", ()),
    ("../shared/fonts/a.woff2", ("../shared",)),
    ("../shared/fonts/a.woff2", ("../other",)),
    ("../sample-kit-b/x.woff2", ("../sample-kit-b",)),
    ("", ()),
    (".", ()),
    ("fonts//a.woff2", ()),
    ("no/such/dir/../file", ()),
)
SIZES_TEXT = (
    (0, 0),
    (1, 1),
    (2, 12345),
    (3, 1023),
    (1, 1024),
    (5, 1536),
    (12, 2560),
    (0, 51),
    (2, 5 * 1024 * 1024 + 7),
)


def _dump(document: dict[str, object]) -> str:
    return json.dumps(document, indent=1, ensure_ascii=False) + "\n"


def banner_vectors() -> dict[str, str]:
    """File name under tests/data/parity/ -> text; split so that no file passes the large-file hook (500 KB)."""
    sample_kit = ROOT / KITS["sample"]
    head: dict[str, object] = {
        "kits": KITS,
        "brands": {
            name: {"kit": kit, "edits": [list(edit) for edit in edits]}
            for name, (kit, edits) in BRANDS.items()
        },
    }
    banners = _banner_vectors()
    half = len(banners) // 2
    rest: dict[str, object] = {
        "num": [[value, banner.num(value)] for value in NUMS],
        "weight_distance": [
            {"weight": weight, "target": target, "out": _weight(weight, target)}
            for weight in WEIGHTS
            for target in (600, 400, 900)
        ],
        "default_required_chars": fonts.DEFAULT_REQUIRED_CHARS,
        "ukrainian_upper": fonts.UKRAINIAN_UPPER,
        "brand_rows": _brand_vectors(),
        "unescape": [[text, html.unescape(text)] for text in UNESCAPES],
        "ranges": [{"spec": spec, **_outcome(lambda spec=spec: fonts.parse_ranges(spec))} for spec in RANGES],
        "missing_chars": [
            {
                "file": rel,
                "chars": chars,
                "range": spec,
                **_outcome(lambda r=rel, c=chars, s=spec: fonts.missing_chars(ROOT / r, c, s)),
            }
            for rel, chars, spec in MISSING
        ],
        "size_text": [[count, size, fonts.size_text(count, size)] for count, size in SIZES_TEXT],
        "locate": [
            {"rel": rel, "family_dirs": list(dirs), "out": _rel(fonts.locate(sample_kit, rel, dirs))}
            for rel, dirs in LOCATES
        ],
        "data_uri": fonts.data_uri(sample_kit / "fonts" / "inter-semibold-subset.woff2"),
    }
    return {
        "banner.json": _dump({**head, **rest}),
        "banner-faces.json": _dump({**head, "faces": [_face_vector(rel) for rel in FACE_FILES]}),
        "banner-render-a.json": _dump({**head, "banners": banners[:half]}),
        "banner-render-b.json": _dump({**head, "banners": banners[half:]}),
        "banner-lockups.json": _dump({**head, "lockups": _lockup_vectors(), "assets": _asset_vectors()}),
    }


def _weight(weight: int | str, target: int) -> int:
    return banner.weight_distance(banner_file(weight), target)


def banner_file(weight: int | str) -> FontFile:
    return FontFile(path="a.woff2", weight=weight)
