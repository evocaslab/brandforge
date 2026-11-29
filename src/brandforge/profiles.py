"""Must-haves per kit profile: the master forms and generated files a kit of each `profile:` should have.

One table, read by `report` (missing forms and files). A `cli` or `library` kit is not installed as an app, so it
needs no maskable icon, apple-touch icon or web-manifest icons; a `docs` site needs the browser-tab icons only.
"""

from dataclasses import dataclass

from .config import Profile


@dataclass(frozen=True)
class MustHaves:
    forms: tuple[str, ...]  # master forms (`assets[].form`)
    files: tuple[str, ...]  # paths under `generated/`


_WEB_FILES = (
    "favicon.svg",
    "favicon.ico",
    "png/apple-touch-icon.png",
    "png/icon-192.png",
    "png/icon-512.png",
    "png/icon-maskable-512.png",
    "tokens.css",
)

MUST_HAVES: dict[Profile, MustHaves] = {
    "web": MustHaves(forms=("mark", "maskable"), files=_WEB_FILES),
    "cli": MustHaves(forms=("mark",), files=("favicon.svg", "tokens.css")),
    "library": MustHaves(forms=("mark",), files=("favicon.svg", "tokens.css")),
    "docs": MustHaves(forms=("mark",), files=("favicon.svg", "favicon.ico", "tokens.css")),
}
