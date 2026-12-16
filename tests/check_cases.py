"""Vectors for `check`: the report, the text output and the exit codes Python gives for the golden sample kit with edits.

A scenario is the sample kit (`tests/golden/sample-kit`, built, so it is clean) plus text edits of `brand.yaml` (each
replaces the first match), files written (text) and files deleted. The vector holds the `--json` document, the text
output and the exit codes of `check` and `check --strict`; the Rust test applies the same operations to a temporary
copy of the kit and compares the parsed documents (`crates/brandforge/tests/parity_check.rs`).

Two messages differ on purpose and the Rust test compares them by code, severity and place only: `font-unreadable`
(the text in brackets is the font reader's) and, for a few XML mistakes the Rust parser words differently,
`svg-invalid` (see `svgtools/xml.rs`).
"""

import json
import shutil
import tempfile
from pathlib import Path
from typing import TypedDict

from typer.testing import CliRunner

from brandforge.cli import app

ROOT = Path(__file__).parent.parent
SAMPLE = ROOT / "tests" / "golden" / "sample-kit"

type Edit = tuple[str, str]


class Scenario(TypedDict):
    """One scenario as it is dumped: its id and the edits, writes and deletes applied to the sample kit."""

    id: str
    edits: list[list[str]]
    writes: dict[str, str]
    deletes: list[str]


SVG = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">{}</svg>'
DOT = '<circle cx="32" cy="32" r="16" fill="#FFFFFF"/>'
TILE = SVG.format('<rect width="64" height="64" rx="14" fill="#0F766E"/>' + DOT)
LOCKUP = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 64" aria-label="Example Co">'
    "<title>Example Co</title>"
    '<circle cx="32" cy="32" r="20" fill="#0F766E"/>'
    '<text x="64" y="40" fill="#10231F" class="t" font-family="Inter, sans-serif" font-size="24" '
    'font-weight="600">Example Co</text></svg>'
)
SVG_SPIN = SVG.format(
    "<style>@keyframes s{to{transform:rotate(360deg)}}.p{animation:s 2s linear infinite}</style>"
    '<rect class="p" x="10" y="10" width="44" height="44" fill="#0F766E"/>'
)
SVG_GUARDED = SVG.format(
    "<style>@media (prefers-reduced-motion: no-preference){@keyframes s{to{opacity:0}}.p{animation:s 2s infinite}}</style>"
    '<rect class="p" x="10" y="10" width="44" height="44" fill="#0F766E"/>'
)
SVG_A = SVG.format('<circle cx="32" cy="32" r="22" fill="#0F766E"/>')
DEVELOPMENT = """
development:
  items:
    - id: mark-tail
      title: {en: Mark tail curl, uk: Хвостик знака}
      kind: mark
      status: exploring
      pick: round
      variants:
        - {id: round, label: Round, author: Ana, date: "2026-11-20", path: dev/round.svg}
        - {id: square, label: Square, author: Bo, date: "2026-11-21", path: dev/square.svg}
"""


def _brand_text() -> str:
    return (SAMPLE / "brand.yaml").read_text(encoding="utf-8")


def _cut(start: str, end: str, *, keep_end: bool = True) -> Edit:
    """An edit that removes `start` up to `end` of the sample brand.yaml."""
    text = _brand_text()
    first = text.index(start)
    last = text.index(end, first)
    return (text[first : last if keep_end else last + len(end)], "")


def _scenario(
    name: str,
    *,
    edits: tuple[Edit, ...] = (),
    writes: dict[str, str] | None = None,
    deletes: tuple[str, ...] = (),
) -> Scenario:
    return {
        "id": name,
        "edits": [list(edit) for edit in edits],
        "writes": writes or {},
        "deletes": list(deletes),
    }


def _mark(text: str) -> str:
    """The sample's mark master with `text` before the closing tag."""
    master = (SAMPLE / "masters" / "mark.svg").read_text(encoding="utf-8")
    return master.replace("</svg>", text + "</svg>")


def _no_font() -> Edit:
    return _cut(
        "    license_file: legal/OFL-Inter.txt\n",
        "      - {path: fonts/inter-semibold-subset.woff2, weight: 600}\n",
        keep_end=False,
    )


def scenarios() -> list[Scenario]:
    still = ("path: masters/still.svg", "path: masters/still.png")
    animation_block = _cut("    animation:\n", "  - {id: maskable")
    out = [
        _scenario("sample"),
        _scenario("not-built", deletes=("generated/manifest.json",)),
        _scenario("config-invalid", writes={"brand.yaml": "schema: 2\n"}),
        _scenario(
            "config-invalid-several",
            edits=(("default_language: en", "default_language: de"), ("schema: 1", "schema: 1\nextra: 1")),
        ),
        _scenario("contrast-none", edits=(_cut("pairs:\n", "# Offline fallback"),)),
        _scenario(
            "contrast-fail", edits=(('muted:      {light: "#4B5F5A"', 'muted:      {light: "#C0C8C6"'),)
        ),
        _scenario(
            "extension-contrast",
            edits=(
                ('paper:      {light: "#FFFFFF"', 'paper:      {light: "#7A7A7A"'),
                ('primary:    {light: "#0F766E"', 'primary:    {light: "#808080"'),
            ),
            writes={
                name: (SAMPLE / "masters" / name).read_text(encoding="utf-8").replace("#0F766E", "#808080")
                for name in ("mark.svg", "small-mark.svg")
            },
        ),
        _scenario(
            "terminal-contrast", edits=(('muted:      {light: "#4B5F5A"', 'muted:      {light: "#777777"'),)
        ),
        _scenario("banner-no-font", edits=(_no_font(),)),
        _scenario("banner-glyph-missing", edits=(("  en: Example Co\n", "  en: Example 中\n"),)),
        _scenario(
            "banner-contrast", edits=(('ink:        {light: "#10231F"', 'ink:        {light: "#AAAAAA"'),)
        ),
        _scenario(
            "colour-map-ambiguous",
            edits=(('muted:      {light: "#4B5F5A"', 'muted:      {light: "#10231F"'),),
        ),
        _scenario(
            "cvd-indistinct",
            edits=(
                (
                    'primary:    {light: "#0F766E", dark: "#5EEAD4"',
                    'primary:    {light: "#B91C1D", dark: "#FCA5A6"',
                ),
            ),
        ),
        _scenario("font-fallback-generic", edits=(("Consolas, monospace]", "Consolas]"),)),
        _scenario("font-license-missing", deletes=("legal/OFL-Inter.txt",)),
        _scenario(
            "font-license-unset",
            edits=(("    license_file: legal/OFL-Inter.txt\n", ""),),
        ),
        _scenario("font-file-missing", deletes=("fonts/inter-semibold-subset.woff2",)),
        _scenario("font-not-woff2-text", writes={"fonts/inter-regular-subset.woff2": "not a font"}),
        _scenario(
            "font-not-woff2-extension",
            edits=(("fonts/inter-semibold-subset.woff2", "fonts/inter-semibold-subset.ttf"),),
            writes={"fonts/inter-semibold-subset.ttf": "wOF2 body"},
        ),
        _scenario("font-unreadable", writes={"fonts/inter-regular-subset.woff2": "wOF2 not really a font"}),
        _scenario(
            "font-glyphs-missing",
            edits=(("    family: Inter\n", '    family: Inter\n    required_chars: "中文a"\n'),),
        ),
        _scenario("asset-path", edits=(("path: masters/still.svg", "path: ../outside.svg"),)),
        _scenario("asset-missing", deletes=("masters/still.svg",)),
        _scenario("asset-not-svg", edits=(still,), writes={"masters/still.png": "x"}),
        _scenario("svg-size", edits=(("svg_bytes: 8192", "svg_bytes: 100"),)),
        _scenario(
            "svg-size-asset",
            edits=(("path: masters/still.svg, label", "path: masters/still.svg, max_bytes: 64, label"),),
        ),
        _scenario(
            "svg-unsafe",
            writes={
                "masters/mark.svg": _mark(
                    '<image href="https://example.com/x.png"/><script>alert(1)</script><foreignObject/>'
                )
            },
        ),
        _scenario(
            "svg-no-viewbox",
            writes={
                "masters/still.svg": '<svg xmlns="http://www.w3.org/2000/svg"><rect width="1" height="1"/></svg>'
            },
            deletes=("generated/manifest.json",),
        ),
        _scenario(
            "svg-not-square",
            writes={
                "masters/mark.svg": '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 32"><rect width="1" height="1"/></svg>'
            },
        ),
        _scenario(
            "svg-colour-unsupported",
            writes={"masters/mark.svg": _mark('<rect width="2" height="2" fill="red"/>')},
        ),
        _scenario(
            "svg-colour-not-a-role",
            writes={
                "masters/mark.svg": (SAMPLE / "masters" / "mark.svg")
                .read_text(encoding="utf-8")
                .replace("#0F766E", "#123456", 1)
            },
        ),
        _scenario(
            "dark-master-missing",
            edits=(("path: masters/still.svg,", "path: masters/still.svg, dark_path: masters/gone.svg,"),),
        ),
        _scenario(
            "dark-master-bad",
            edits=(
                ("path: masters/still.svg,", "path: masters/still.svg, dark_path: masters/still-dark.svg,"),
            ),
            writes={"masters/still-dark.svg": "<svg><script/><g></svg>"},
        ),
        _scenario(
            "dark-master-ok",
            edits=(
                ("path: masters/still.svg,", "path: masters/still.svg, dark_path: masters/still-dark.svg,"),
            ),
            writes={"masters/still-dark.svg": (SAMPLE / "masters" / "still.svg").read_text(encoding="utf-8")},
        ),
        _scenario("animation-invalid", edits=(('target: "#hub"', 'target: "#nope"'),)),
        _scenario(
            "reduced-motion-missing",
            edits=(animation_block,),
            writes={
                "masters/animated.svg": (SAMPLE / "masters" / "animated.svg")
                .read_text(encoding="utf-8")
                .replace(
                    "<title>",
                    "<style>#ring{animation:spin 1s infinite}@keyframes spin{to{opacity:0}}</style><title>",
                    1,
                )
            },
        ),
        _scenario(
            "reduced-motion-unguarded",
            edits=(animation_block,),
            writes={
                "masters/animated.svg": (SAMPLE / "masters" / "animated.svg")
                .read_text(encoding="utf-8")
                .replace(
                    "<title>",
                    "<style>@media (prefers-reduced-motion: reduce){#ring{animation:none}}"
                    "#ring{animation:spin 1s infinite}@keyframes spin{to{opacity:0}}</style><title>",
                    1,
                )
            },
        ),
        _scenario(
            "animated-not-animated",
            edits=(("{id: mark, form: mark,", "{id: mark, form: mark, animated: true,"),),
        ),
        _scenario("animated-undeclared", writes={"masters/mark.svg": SVG_GUARDED}),
        _scenario(
            "safe-zone-outside",
            writes={
                "masters/maskable.svg": SVG.format(
                    '<rect width="64" height="64" fill="#0F766E"/>'
                    '<path d="M32 2 L58 17 L58 47 L32 62 L6 47 L6 17 Z" fill="#FFFFFF"/>'
                )
            },
        ),
        _scenario(
            "safe-zone-unverified",
            writes={
                "masters/maskable.svg": SVG.format(
                    '<rect width="64" height="64" fill="#0F766E"/>'
                    '<circle cx="32" cy="32" r="5" fill="#FFFFFF" transform="translate(40 0)"/>'
                )
            },
        ),
        _scenario(
            "dark-look",
            edits=(("assets:\n", "assets:\n  - {id: tile, form: mark, path: masters/tile.svg}\n"),),
            writes={"masters/tile.svg": TILE},
        ),
        _scenario(
            "dark-look-accepted",
            edits=(
                (
                    "assets:\n",
                    "assets:\n  - {id: tile, form: mark, path: masters/tile.svg, accept_dark_look: true}\n",
                ),
            ),
            writes={"masters/tile.svg": TILE},
        ),
        _scenario(
            "lockup-ok",
            edits=(("assets:\n", "assets:\n  - {id: lockup, form: lockup, path: masters/lockup.svg}\n"),),
            writes={"masters/lockup.svg": LOCKUP},
        ),
        _scenario(
            "lockup-no-font",
            edits=(
                ("assets:\n", "assets:\n  - {id: lockup, form: lockup, path: masters/lockup.svg}\n"),
                _no_font(),
            ),
            writes={"masters/lockup.svg": LOCKUP},
        ),
        _scenario(
            "lockup-glyph-missing",
            edits=(("assets:\n", "assets:\n  - {id: lockup, form: lockup, path: masters/lockup.svg}\n"),),
            writes={"masters/lockup.svg": LOCKUP.replace(">Example Co</text>", ">Example 中</text>")},
        ),
        _scenario(
            "lockup-text-unsupported",
            edits=(("assets:\n", "assets:\n  - {id: lockup, form: lockup, path: masters/lockup.svg}\n"),),
            writes={
                "masters/lockup.svg": LOCKUP.replace(
                    ">Example Co</text>", "><tspan>Example Co</tspan></text>"
                )
            },
        ),
        _scenario("generated-stale", deletes=("generated/tokens.css",)),
        _scenario(
            "generated-stale-edit",
            edits=(('danger:     {light: "#B91C1C"', 'danger:     {light: "#B91C1D"'),),
        ),
        _scenario("generated-missing", deletes=("generated/mark-dark.svg",)),
        _scenario("download-path", edits=(("{path: masters/mark.svg, label", "{path: ../mark.svg, label"),)),
        _scenario(
            "download-missing", edits=(("{path: masters/mark.svg, label", "{path: masters/gone.svg, label"),)
        ),
        _scenario("download-generated-missing", deletes=("generated/mark-mono.svg",)),
        _scenario("section-missing", deletes=("book/voice.uk.md",)),
        _scenario(
            "section-type",
            edits=(("book/voice.uk.md", "book/voice.uk.txt"),),
            writes={"book/voice.uk.txt": "text"},
        ),
        _scenario(
            "section-unsafe", writes={"book/voice.en.md": "# Voice\n\n![x](https://example.com/x.png)\n"}
        ),
        _scenario(
            "section-unsafe-html",
            edits=(("book/voice.en.md", "book/voice.en.html"),),
            writes={
                "book/voice.en.html": (
                    '<p onclick="x()">Hi</p><script>1</script><iframe src="//e.com/a"></iframe>'
                    '<style>@import "x.css"; a{background:url(https://e.com/b.png)}</style><a href="javascript:x()">y</a>'
                )
            },
        ),
        _scenario(
            "section-path-outside",
            edits=(("book/voice.uk.md", "../voice.uk.md"),),
        ),
        _scenario("licence-missing", edits=(_cut("# Who owns the marks", "# Optional brand-book"),)),
        _scenario("licence-text-missing", deletes=("legal/all-rights-reserved.txt",)),
        _scenario(
            "licence-text-unset",
            edits=(("  license_file: legal/all-rights-reserved.txt\n", ""),),
        ),
        _scenario(
            "licence-asset-override",
            edits=(
                ("  trademark:\n", "  assets:\n    mark: {artwork_license: LicenseRef-Mark}\n  trademark:\n"),
            ),
        ),
        _scenario(
            "licence-spdx",
            edits=(
                (
                    "LicenseRef-All-Rights-Reserved\n  license_file: legal/all-rights-reserved.txt",
                    "CC-BY-4.0",
                ),
            ),
            deletes=("legal/all-rights-reserved.txt",),
        ),
    ]
    out += _development_scenarios()
    out += _xml_scenarios()
    return out


def _development_scenarios() -> list[Scenario]:
    base = {"dev/round.svg": SVG_A, "dev/square.svg": SVG_A.replace("#0F766E", "#B45309")}
    insert = ("# Optional brand-book", DEVELOPMENT.lstrip("\n") + "\n# Optional brand-book")
    return [
        _scenario("development-ok", edits=(insert,), writes=base),
        _scenario("development-variant-missing", edits=(insert,), writes={"dev/round.svg": SVG_A}),
        _scenario(
            "development-variant-path",
            edits=(insert, ("path: dev/square.svg", "path: ../outside.svg")),
            writes=base,
        ),
        _scenario(
            "development-variant-not-svg",
            edits=(insert, ("path: dev/square.svg", "path: dev/square.png")),
            writes={**base, "dev/square.png": "x"},
        ),
        _scenario(
            "development-variant-unguarded", edits=(insert,), writes={**base, "dev/square.svg": SVG_SPIN}
        ),
        _scenario(
            "development-variant-unsafe",
            edits=(insert,),
            writes={
                **base,
                "dev/square.svg": SVG.format('<script>alert(1)</script><rect width="9" height="9"/>'),
            },
        ),
        _scenario(
            "development-variant-invalid",
            edits=(insert,),
            writes={**base, "dev/square.svg": "<svg><g></svg>"},
        ),
    ]


XML_CASES = {
    "mismatched": "<svg><g></svg>",
    "empty": "",
    "unclosed": '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"><g>',
    "junk-after": '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"/><svg/>',
    "duplicate-attribute": '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1" viewBox="0 0 2 2"/>',
    "unbound-prefix": '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"><x:g/></svg>',
    "undefined-entity": '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1">&nope;</svg>',
    "bare-text": "not xml",
    "unterminated-tag": '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"',
    "bad-attribute": '<svg xmlns="http://www.w3.org/2000/svg" viewBox=0 0 1 1/>',
    "multiline-mismatch": '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1">\n<g>\n</svg>',
}


# Python stops with a traceback here (an uncaught ParseError or ValueError from `build.plan` inside `check`, exit 1).
# The Rust `check` reports `generated-unchecked` instead and goes on; the vector records the crash, and the Rust test
# pins its own answer.
CRASHES = {
    "crash-invalid-mark-built": {"masters/mark.svg": "<svg><g></svg>"},
    "crash-no-viewbox-built": {
        "masters/mark.svg": '<svg xmlns="http://www.w3.org/2000/svg"><rect width="1" height="1"/></svg>'
    },
}


def _xml_scenarios() -> list[Scenario]:
    # An unbuilt kit: a built one makes Python's `build` plan crash on a broken mark master (see CRASHES).
    unbuilt = ("generated/manifest.json",)
    cases = [
        _scenario(f"svg-invalid-{name}", writes={"masters/mark.svg": text}, deletes=unbuilt)
        for name, text in XML_CASES.items()
    ]
    return [*cases, *(_scenario(name, writes=writes) for name, writes in CRASHES.items())]


def _run(scenario: Scenario, directory: Path) -> dict[str, object]:
    kit = directory / "brand"
    shutil.copytree(SAMPLE, kit)
    brand = kit / "brand.yaml"
    text = brand.read_text(encoding="utf-8")
    for old, new in scenario["edits"]:
        assert old in text, (scenario["id"], old)
        text = text.replace(old, new, 1)
    brand.write_text(text, encoding="utf-8")
    for rel, content in scenario["writes"].items():
        (kit / rel).parent.mkdir(parents=True, exist_ok=True)
        (kit / rel).write_text(content, encoding="utf-8")
    for rel in scenario["deletes"]:
        (kit / rel).unlink()
    runner = CliRunner()
    plain = runner.invoke(app, ["check", str(kit)])
    strict = runner.invoke(app, ["check", str(kit), "--strict"])
    document = runner.invoke(app, ["check", str(kit), "--json"])
    strict_document = runner.invoke(app, ["check", str(kit), "--json", "--strict"])
    if plain.exception is not None and not isinstance(plain.exception, SystemExit):
        return {**scenario, "crash": type(plain.exception).__name__}
    return {
        **scenario,
        "text": plain.output,
        "exit": plain.exit_code,
        "strict_exit": strict.exit_code,
        "json": json.loads(document.output),
        "strict_json_ok": json.loads(strict_document.output)["ok"],
    }


def check_vectors() -> dict[str, str]:
    """File name under tests/data/parity/ -> text."""
    results: list[dict[str, object]] = []
    for scenario in scenarios():
        with tempfile.TemporaryDirectory() as directory:
            results.append(_run(scenario, Path(directory)))
    ids = [str(result["id"]) for result in results]
    assert len(ids) == len(set(ids)), "duplicate scenario ids"
    parts = "abcd"
    size = -(-len(results) // len(parts))
    return {
        f"check-{part}.json": _dump(results[index * size : (index + 1) * size])
        for index, part in enumerate(parts)
    }


def _dump(results: list[dict[str, object]]) -> str:
    """One line per scenario: a report's contrast rows are long, and indentation would triple the size (500 KB cap)."""
    lines = ",\n".join(
        f"  {json.dumps(result, ensure_ascii=False, separators=(',', ':'))}" for result in results
    )
    return f'{{\n "checks": [\n{lines}\n ]\n}}\n'
