"""Synthetic apps for `init --from`: what the Python tool guesses, as vectors the Rust port must match."""

import json
import tempfile
from pathlib import Path

from brandforge.bootstrap import bootstrap

TEMPLATES = Path(__file__).parent.parent / "src" / "brandforge" / "templates" / "init"


def _svg(*fills: str) -> str:
    shapes = "".join(f'<circle cx="16" cy="16" r="12" fill="{fill}"/>' for fill in fills)
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32">{shapes}</svg>\n'


def _html(title: str, theme: str) -> str:
    return f'<TITLE>\n  {title} </TITLE>\n<meta name="theme-color" content="{theme}">\n'


CASES: dict[str, dict[str, str]] = {
    "empty": {},
    "manifest": {
        "public/favicon.svg": _svg("#C2410C"),
        "public/logo.svg": _svg("#c2410c"),
        "public/icons/app-maskable.svg": _svg("#C2410C"),
        "public/avatar.svg": _svg("#111111"),
        "public/manifest.json": json.dumps(
            {"name": "Demo App", "theme_color": "#c2410c", "background_color": "#FFF7ED", "icons": []}
        ),
    },
    "html": {
        "web/demo/public/index.html": _html("Demo's Site", "#abc"),
        "web/demo/public/brand-icon.svg": _svg("#123456"),
    },
    "dominant": {
        "assets/shape.svg": _svg("#000", "#FFFFFF", "#7C3AED", "#2563eb", "#2563EB", "#7c3aed"),
        "static/too/deep/down/hidden-logo.svg": _svg("#FF0000"),
    },
    "skips": {
        "public/node_modules/logo.svg": _svg("#FF0000"),
        "public/dist/mark.svg": _svg("#FF0000"),
        "public/brand/logo.svg": _svg("#FF0000"),
        "public/one/two/three/logo.svg": _svg("#FF0000"),
        "public/empty-logo.svg": "",
        "public/manifest.json": "{not json",
        "site/site.webmanifest": json.dumps({"short_name": "ignored"}),
    },
    "bad-colours": {
        "public/mark.svg": _svg("#B45309"),
        "manifest.webmanifest": json.dumps(
            {"name": "", "short_name": "Short", "theme_color": "#12345", "background_color": "red"}
        ),
    },
}


def _run(files: dict[str, str]) -> dict[str, object]:
    with tempfile.TemporaryDirectory() as temporary:
        app = Path(temporary)
        for name, text in files.items():
            (app / name).parent.mkdir(parents=True, exist_ok=True)
            _ = (app / name).write_text(text, encoding="utf-8")
        guess = bootstrap(app, app)
        kit = app / "brand"
        changed = {}
        for name in ["brand.yaml", *(f"masters/{p.name}" for p in sorted((kit / "masters").iterdir()))]:
            text = (kit / name).read_text(encoding="utf-8")
            if text != (TEMPLATES / name).read_text(encoding="utf-8"):
                changed[name] = text
        return {"files": files, "notes": guess.notes, "changed": changed}


def bootstrap_vectors() -> str:
    document = {"cases": {name: _run(files) for name, files in CASES.items()}}
    return json.dumps(document, indent=1, ensure_ascii=False) + "\n"
