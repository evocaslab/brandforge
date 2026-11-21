"""The brand.yaml model: parsed once into strict pydantic models (parse, don't validate)."""

import re
from pathlib import Path
from typing import Annotated, Literal, Self

import yaml
from pydantic import BaseModel, ConfigDict, Field, StringConstraints, ValidationError, model_validator

BRAND_FILE = "brand.yaml"
KIT_DIR = "brand"
GENERATED_DIR = "generated"

HEX_RE = re.compile(r"^#[0-9A-Fa-f]{6}$")

type Form = Literal[
    "mark",
    "small-mark",
    "circle-safe",
    "still",
    "animated",
    "maskable",
    "mono",
    "favicon",
    "lockup",
]
type Theme = Literal["light", "dark"]
type PairKind = Literal["text", "large-text", "ui"]
type PairLevel = Literal["aa", "aaa"]

type Hex = Annotated[str, StringConstraints(pattern=HEX_RE.pattern)]
type Slug = Annotated[str, StringConstraints(pattern=r"^[a-z][a-z0-9-]*$")]
type LangCode = Annotated[str, StringConstraints(pattern=r"^[a-z]{2,3}(-[A-Za-z0-9]+)*$")]
type Localized = dict[str, str]

# Forms a master SVG may have. `favicon` and `mono` are mostly generated, `mono` may also be drawn by hand.
MASTER_FORMS: tuple[str, ...] = (
    "mark",
    "small-mark",
    "circle-safe",
    "still",
    "animated",
    "maskable",
    "mono",
    "lockup",
)
# Forms that get a generated one-colour variant unless the asset says otherwise.
MONO_DEFAULT_FORMS: frozenset[str] = frozenset({"mark", "small-mark", "still", "circle-safe"})


class _Strict(BaseModel):
    model_config = ConfigDict(extra="forbid", strict=True, frozen=True)


class Language(_Strict):
    code: LangCode
    label: Annotated[str, StringConstraints(min_length=1, max_length=4)]
    name: str | None = None


class Role(_Strict):
    light: Hex
    dark: Hex
    meaning: Localized | None = None

    def value(self, theme: str) -> str:
        return self.dark if theme == "dark" else self.light


class Pair(_Strict):
    fg: Slug
    bg: Slug
    kind: PairKind = "text"
    level: PairLevel = "aa"
    use: str = ""
    themes: list[Theme] = ["light", "dark"]


class Font(_Strict):
    family: str = Field(min_length=1)
    fallback: list[str] = Field(min_length=1)
    license: str | None = None
    note: str | None = None


class Asset(_Strict):
    id: Slug
    form: Form
    path: str
    label: Localized | None = None
    animated: bool = False
    dark: bool = True
    mono: bool | None = None
    max_bytes: int | None = Field(default=None, gt=0)
    safe_radius: float | None = Field(default=None, gt=0, le=0.5)

    @property
    def is_animated(self) -> bool:
        return self.animated or self.form == "animated"

    @property
    def make_mono(self) -> bool:
        return self.form in MONO_DEFAULT_FORMS if self.mono is None else self.mono


class Budgets(_Strict):
    svg_bytes: int = Field(default=8192, gt=0)
    animated_svg_bytes: int = Field(default=16384, gt=0)


class Icons(_Strict):
    background_role: Slug = "paper"


class Brand(_Strict):
    schema_version: Literal[1] = Field(alias="schema")
    name: Localized
    tagline: Localized
    mission: Localized
    vision: Localized
    languages: list[Language] = Field(min_length=1)
    default_language: LangCode
    roles: dict[Slug, Role] = Field(min_length=1)
    pairs: list[Pair] = []
    fonts: dict[Slug, Font] = {}
    assets: list[Asset] = Field(min_length=1)
    budgets: Budgets = Budgets()
    icons: Icons = Icons()

    @property
    def codes(self) -> tuple[str, ...]:
        return tuple(lang.code for lang in self.languages)

    def asset_by_id(self, asset_id: str) -> Asset | None:
        return next((asset for asset in self.assets if asset.id == asset_id), None)

    @model_validator(mode="after")
    def _consistent(self) -> Self:
        codes = set(self.codes)
        problems: list[str] = []
        if len(codes) != len(self.languages):
            problems.append("languages: duplicate code")
        if self.default_language not in codes:
            problems.append(f"default_language {self.default_language!r} is not in languages")
        texts: dict[str, Localized | None] = {
            "name": self.name,
            "tagline": self.tagline,
            "mission": self.mission,
            "vision": self.vision,
        }
        texts.update({f"roles.{key}.meaning": role.meaning for key, role in self.roles.items()})
        texts.update({f"assets.{asset.id}.label": asset.label for asset in self.assets})
        for where, text in texts.items():
            if text is not None and set(text) != codes:
                problems.append(f"{where}: keys {sorted(text)} must equal languages {sorted(codes)}")
        for pair in self.pairs:
            problems.extend(
                f"pairs: unknown role {role!r}" for role in (pair.fg, pair.bg) if role not in self.roles
            )
        if self.icons.background_role not in self.roles:
            problems.append(f"icons.background_role: unknown role {self.icons.background_role!r}")
        ids = [asset.id for asset in self.assets]
        if len(set(ids)) != len(ids):
            problems.append("assets: duplicate id")
        if problems:
            raise ValueError("; ".join(problems))
        return self


class ConfigError(Exception):
    """brand.yaml is missing, not YAML, or does not match the model."""

    def __init__(self, problems: list[str]) -> None:
        super().__init__("; ".join(problems))
        self.problems = problems


def find_kit(directory: Path) -> Path:
    """Return the kit directory: `directory` itself or `directory/brand`."""
    for candidate in (directory, directory / KIT_DIR):
        if (candidate / BRAND_FILE).is_file():
            return candidate
    msg = f"no {BRAND_FILE} in {directory} or {directory / KIT_DIR} (create one with `brandkit init`)"
    raise FileNotFoundError(msg)


def parse_brand(text: str) -> Brand:
    try:
        raw: object = yaml.safe_load(text)
    except yaml.YAMLError as exc:
        raise ConfigError([f"not valid YAML: {exc}"]) from exc
    if not isinstance(raw, dict):
        raise ConfigError(["brand.yaml must be a mapping at the top level"])
    try:
        return Brand.model_validate(raw)
    except ValidationError as exc:
        raise ConfigError(
            [
                f"{'.'.join(str(part) for part in err['loc']) or 'brand.yaml'}: {err['msg']}"
                for err in exc.errors()
            ],
        ) from exc


def load_brand(kit: Path) -> Brand:
    return parse_brand((kit / BRAND_FILE).read_text(encoding="utf-8"))
