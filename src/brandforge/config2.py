"""The `schema: 2` file shape of brand.yaml (pre-release until the first public tag).

The file is grouped by what a block is for: `profile` (top level: web, cli, library or docs), `identity`
(assertions), `tokens` (values a program applies: a palette of primitives plus semantic colour roles, type, custom
tokens), `assets`, `outputs` (build targets, `exports` among them), `checks` (policy) and `book`. `normalise` turns a validated schema-2 document into the schema-1 shape that the rest of the tool
(`Brand` in `config.py`) works on, so check, build and book read both versions through one internal model.
Design: the model-and-schema design note of the Rust port, section 1.
"""

import re
from typing import Annotated, Literal, Self, cast

from pydantic import BaseModel, ConfigDict, Field, StringConstraints, model_validator

from .config import (
    NORMALISERS,
    SCHEMA_GROUPED,
    Asset,
    Book,
    Budgets,
    Context,
    CoreValues,
    Cvd,
    Development,
    Font,
    Hex,
    LangCode,
    Language,
    Legal,
    Localized,
    Pair,
    Profile,
    Slug,
    TokenName,
    Voice,
)

ALIAS_RE = r"^\{palette\.[a-z][a-z0-9-]*\}$"
_ALIAS = re.compile(ALIAS_RE)

type Alias = Annotated[str, StringConstraints(pattern=ALIAS_RE)]


class _Strict(BaseModel):
    model_config = ConfigDict(extra="forbid", strict=True, frozen=True)


class Identity(_Strict):
    """Brand assertions: prose per language (every key exists for every language)."""

    name: Localized
    tagline: Localized
    mission: Localized
    vision: Localized
    values: CoreValues | None = None  # 3-5 values, each a word, a line and a behaviour
    voice: Voice | None = None  # how the brand writes: personality, do/don't, banned words, spellings


class ColourRole(_Strict):
    """A semantic colour: light and dark are each a `#RRGGBB` literal or an alias `{palette.<name>}`."""

    light: Hex | Alias
    dark: Hex | Alias
    meaning: Localized | None = None


class TypeTokens(_Strict):
    families: dict[Slug, Font] = {}
    required_chars: str | None = Field(default=None, min_length=1)  # glyphs every font file must cover


class Tokens(_Strict):
    """Design tokens: values only."""

    palette: dict[Slug, Hex] = {}  # primitives, named by the maintainer (`teal-700`)
    colour: dict[Slug, ColourRole] = Field(min_length=1)  # semantic roles, by role not by name
    type: TypeTokens = TypeTokens()
    custom: dict[Slug, dict[TokenName, str | int | float]] = {}  # non-colour tokens: radius, spacing, weights
    colour_map: dict[str, str] = {}  # light colour (hex or role) -> dark colour (hex or role) for the SVGs


class AppIcons(_Strict):
    background_role: Slug = "paper"  # opaque PNGs (apple-touch icon, avatar) sit on this role's light value


class Outputs(_Strict):
    app_icons: AppIcons = AppIcons()
    # Extra export formats (`brandforge formats`): a build target, so it lives here, not at the top level.
    exports: list[Slug] = Field(default=[], json_schema_extra={"uniqueItems": True})


class Checks(_Strict):
    pairs: list[Pair] = []
    cvd: Cvd | None = None
    budgets: Budgets = Budgets()


class Brand2(_Strict):
    """The grouped file shape. Cross-field rules run on the normalised model (`config.Brand`)."""

    schema_version: Literal[2] = Field(alias="schema")
    extends: str | None = Field(
        default=None, min_length=1
    )  # a family brand file, relative to this file (inherit.py)
    profile: Profile = (
        "web"  # top level: what the kit is for, read by report and the outputs, not a token or text
    )
    languages: list[Language] = Field(min_length=1)
    default_language: LangCode
    identity: Identity
    tokens: Tokens
    assets: list[Asset] = Field(min_length=1)
    outputs: Outputs = Outputs()
    checks: Checks = Checks()
    book: Book = Book()
    development: Development | None = None
    legal: Legal | None = None

    @model_validator(mode="after")
    def _aliases_resolve(self) -> Self:
        problems = [
            f"tokens.colour.{role}.{theme}: unknown palette entry {value!r}"
            for role, spec in self.tokens.colour.items()
            for theme, value in (("light", spec.light), ("dark", spec.dark))
            if _ALIAS.match(value) and value[9:-1] not in self.tokens.palette
        ]
        if problems:
            raise ValueError("; ".join(problems))
        return self


def _resolve(value: str, palette: dict[str, str]) -> str:
    return palette[value[9:-1]] if _ALIAS.match(value) else value


def _dump(model: object) -> dict[str, object]:
    return cast("dict[str, object]", model.model_dump(by_alias=True, exclude_none=True))  # pyright: ignore[reportAttributeAccessIssue, reportUnknownMemberType]


def normalise(document: dict[str, object], context: Context | None = None) -> dict[str, object]:
    """A schema-2 document (already shape-checked) as the schema-1 document the internal model reads."""
    brand = Brand2.model_validate(document, context=context)
    palette = brand.tokens.palette
    roles = {
        name: {
            "light": _resolve(role.light, palette),
            "dark": _resolve(role.dark, palette),
            **({} if role.meaning is None else {"meaning": role.meaning}),
        }
        for name, role in brand.tokens.colour.items()
    }
    out: dict[str, object] = {
        "schema": 1,
        **({} if brand.extends is None else {"extends": brand.extends}),
        "profile": brand.profile,
        "languages": [_dump(lang) for lang in brand.languages],
        "default_language": brand.default_language,
        **brand.identity.model_dump(exclude={"voice"}, exclude_none=True),
        "roles": roles,
        "pairs": [_dump(pair) for pair in brand.checks.pairs],
        "fonts": {key: _dump(font) for key, font in brand.tokens.type.families.items()},
        "assets": [_dump(asset) for asset in brand.assets],
        "budgets": _dump(brand.checks.budgets),
        "icons": {"background_role": brand.outputs.app_icons.background_role},
        "exports": list(brand.outputs.exports),
        "book": _dump(brand.book),
        "tokens": brand.tokens.custom,
        "colour_map": brand.tokens.colour_map,
    }
    if brand.tokens.type.required_chars is not None:
        out["required_chars"] = brand.tokens.type.required_chars
    if brand.development is not None:
        out["development"] = _dump(brand.development)
    if brand.legal is not None:
        out["legal"] = _dump(brand.legal)
    if brand.identity.voice is not None:
        out["voice"] = _dump(brand.identity.voice)
    if brand.checks.cvd is not None:
        out["cvd"] = _dump(brand.checks.cvd)
    return out


NORMALISERS[SCHEMA_GROUPED] = normalise
