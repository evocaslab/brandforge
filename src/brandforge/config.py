"""The brand.yaml model: parsed once into strict pydantic models (parse, don't validate)."""

import re
from collections.abc import Callable
from datetime import date
from pathlib import Path
from typing import Annotated, Literal, Self, cast

import yaml
from pydantic import (
    AliasChoices,
    BaseModel,
    ConfigDict,
    Field,
    PrivateAttr,
    StringConstraints,
    ValidationError,
    ValidationInfo,
    model_validator,
)

from .inherit import EXTENDS_KEY, ExtendsError, resolve
from .schema import schema_problems, schema_version

SCHEMA_GROUPED = 2  # the grouped file shape (config2.py); the internal model keeps the schema-1 shape
# Validation context key: the family directories (relative to the kit) of an `extends:` chain, where inherited files
# live. Empty for a kit without `extends:`, so its path rules are unchanged.
FAMILY_DIRS = "family_dirs"
MIN_OWN_VALUES = 3  # a brand without `extends:` lists 3-5 values; a product kit lists 1-5 of its own
type Context = dict[str, object]
# Schema version -> function turning a document of that version into the schema-1 shape. `config2` registers
# itself when the package is imported (`brandforge/__init__.py`), which avoids an import cycle.
NORMALISERS: dict[int, Callable[[dict[str, object], Context], dict[str, object]]] = {}
# The export format names `exports:` may list. `exporters/__init__.py` fills it from its registry when the package is
# imported (the registry renders a `Brand`, so it cannot be imported here without a cycle).
EXPORT_NAMES: list[str] = []
# Hooks `load_brand` runs on a parsed brand, for what depends on the kit's files. `lockup` registers one.
AFTER_LOAD: list[Callable[[Path, Brand], None]] = []
BRAND_FILE = "brand.yaml"
KIT_DIR = "brand"
GENERATED_DIR = "generated"
PREVIEW_FILE = "brand-book.html"  # `brandforge book` output; build never deletes it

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
# What the kit is for; it picks the must-have forms and files (`profiles.MUST_HAVES`). Default `web`.
type Profile = Literal["web", "cli", "library", "docs"]

type Hex = Annotated[str, StringConstraints(pattern=HEX_RE.pattern)]
type Slug = Annotated[str, StringConstraints(pattern=r"^[a-z][a-z0-9-]*$")]
# A token's name inside its group may start with a digit (`space: {"1": 4px}`, `text: {2xl: 2.25rem}`): it is only ever
# the tail of `--<group>-<name>`, which is a valid custom property either way. Quote a bare number in YAML.
type TokenName = Annotated[str, StringConstraints(pattern=r"^[a-z0-9][a-z0-9-]*$")]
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


def family_dirs_of(info: ValidationInfo) -> tuple[str, ...]:
    context = cast("object", info.context)
    if not isinstance(context, dict):
        return ()
    dirs = cast("Context", context).get(FAMILY_DIRS, ())
    return tuple(cast("tuple[str, ...]", dirs))


def in_family_dir(rel: str, family_dirs: tuple[str, ...]) -> str:
    """`rel` without the family directory it starts with (an inherited file), else `rel` unchanged."""
    return next((rel[len(d) + 1 :] for d in family_dirs if rel.startswith(f"{d}/")), rel)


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


UNICODE_RANGE_RE = (
    r"^U\+[0-9A-Fa-f?]{1,6}(-[0-9A-Fa-f]{1,6})?(\s*,\s*U\+[0-9A-Fa-f?]{1,6}(-[0-9A-Fa-f]{1,6})?)*$"
)


class FontFile(_Strict):
    """One self-hosted font file (woff2) of a role: a path inside the kit plus its `@font-face` descriptors."""

    path: str = Field(min_length=1)
    weight: (
        Annotated[int, Field(ge=1, le=1000)]
        | Annotated[str, StringConstraints(pattern=r"^\d{1,4}( \d{1,4})?$")]
    ) = 400
    style: Literal["normal", "italic"] = "normal"
    unicode_range: Annotated[str, StringConstraints(pattern=UNICODE_RANGE_RE)] | None = None

    @model_validator(mode="after")
    def _relative_path(self, info: ValidationInfo) -> Self:
        # An inherited file sits in a family directory (`../family/fonts/x.woff2`); below it the same rule holds.
        rel = in_family_dir(self.path.replace("\\", "/"), family_dirs_of(info))
        parts = rel.split("/")
        if self.path.startswith(("/", "\\")) or ".." in parts or ":" in parts[0]:
            msg = f"font path {self.path!r} must be relative to the kit and stay inside it"
            raise ValueError(msg)
        return self


class Font(_Strict):
    family: str = Field(min_length=1)
    fallback: list[str] = Field(min_length=1)
    license: str | None = None
    note: str | None = None
    files: list[FontFile] = []
    license_file: str | None = None  # path in the kit; required by `check` for an OFL font that has files
    required_chars: str | None = Field(default=None, min_length=1)  # overrides the brand's set for this font


type Preset = Literal[
    "draw-in", "draw-fill", "fade", "fade-out", "slide", "colour", "settle-rotate", "spin", "pulse"
]
type Replay = Literal["hover", "focus"]
type Offset = Annotated[list[float], Field(min_length=2, max_length=2)]
type HexColour = Annotated[str, StringConstraints(pattern=r"^#[0-9A-Fa-f]{6}$")]

SELECTOR_RE = r"^[#.][A-Za-z_][\w-]*$"
# Extra fields each preset accepts besides target, start and duration.
PRESET_FIELDS: dict[str, frozenset[str]] = {
    "draw-in": frozenset({"ease"}),
    "draw-fill": frozenset({"ease"}),
    "fade": frozenset({"ease", "opacity", "back"}),
    "fade-out": frozenset({"ease", "opacity", "back"}),
    "slide": frozenset({"ease", "from_offset", "to_offset", "back"}),
    "colour": frozenset({"ease", "from_colour", "to_colour", "back"}),
    "settle-rotate": frozenset({"ease", "from_angle", "origin"}),
    "spin": frozenset({"direction", "speed", "spin_up", "settle", "end", "origin"}),
    "pulse": frozenset({"count", "scale", "origin"}),
}
# The presets that can share a target's timeline and loop, by the property each one drives.
TIMELINE_CHANNELS: dict[str, str] = {
    "fade": "opacity",
    "fade-out": "opacity",
    "slide": "translate",
    "colour": "paint",
}


class AnimPart(_Strict):
    """One animated part of a master SVG: the elements it targets (`#id` or `.class`) and a preset."""

    target: Annotated[str, StringConstraints(pattern=SELECTOR_RE)]
    preset: Preset
    start: float = Field(default=0, ge=0)
    duration: float | None = Field(default=None, gt=0)
    ease: Annotated[str, StringConstraints(pattern=r"^[A-Za-z0-9(),.\- ]+$")] | None = None
    from_angle: float | None = None  # settle-rotate: degrees to start from (default -30)
    origin: Annotated[list[float], Field(min_length=2, max_length=2)] | None = (
        None  # rotation/scale centre [x, y] in viewBox units (default: element centre)
    )
    direction: Literal["cw", "ccw"] | None = None  # spin
    speed: float | None = Field(default=None, gt=0)  # spin: turns per second at cruise
    spin_up: float | None = Field(default=None, ge=0)  # spin: seconds of acceleration
    settle: float | None = Field(default=None, ge=0)  # spin: seconds of braking to rest
    end: Literal["settle", "idle"] | None = None  # spin: come to rest (default) or keep turning slowly
    count: int | None = Field(default=None, ge=1, le=10)  # pulse: beats
    scale: float | None = Field(default=None, gt=1, le=2)  # pulse: peak scale
    from_offset: Offset | None = None  # slide: [x, y] to start from, in viewBox units (default [0, 0])
    to_offset: Offset | None = None  # slide: [x, y] to end at (default [0, 0], the master's place)
    opacity: float | None = Field(default=None, ge=0, le=1)  # fade: start at; fade-out: end at (default 0)
    from_colour: HexColour | None = None  # colour: start from (default: the element's own paint)
    to_colour: HexColour | None = None  # colour: end at (default: the element's own paint)
    back: bool | None = None  # fade, fade-out, slide, colour: there in the first half, back in the second

    @model_validator(mode="after")
    def _fields_fit_preset(self) -> Self:
        allowed = PRESET_FIELDS[self.preset]
        extra = [
            name for name in PRESET_FIELDS_ALL if name not in allowed and getattr(self, name) is not None
        ]
        if extra:
            msg = f"preset {self.preset!r} does not take {', '.join(extra)}"
            raise ValueError(msg)
        if self.preset == "spin" and self.speed is None:
            msg = "preset 'spin' needs `speed` (turns per second)"
            raise ValueError(msg)
        if self.preset == "slide" and self.from_offset is None and self.to_offset is None:
            msg = "preset 'slide' needs `from_offset` or `to_offset`"
            raise ValueError(msg)
        if self.preset == "colour" and self.from_colour is None and self.to_colour is None:
            msg = "preset 'colour' needs `from_colour` or `to_colour`"
            raise ValueError(msg)
        return self


PRESET_FIELDS_ALL: tuple[str, ...] = (
    "ease",
    "from_angle",
    "origin",
    "direction",
    "speed",
    "spin_up",
    "settle",
    "end",
    "count",
    "scale",
    "from_offset",
    "to_offset",
    "opacity",
    "from_colour",
    "to_colour",
    "back",
)


class Animation(_Strict):
    """Declared animation of a master: parts and presets; `build` writes the animated SVG and a loader."""

    duration: float = Field(gt=0, le=30)  # total seconds of the sequence (one cycle when it loops)
    parts: list[AnimPart] = Field(min_length=1)
    replay: list[Replay] = []
    loop: bool = False  # repeat the whole sequence for ever (fade, fade-out, slide and colour parts only)
    # The frame shown without motion: "end" or a time in seconds (default: the master itself).
    still: Literal["end"] | Annotated[float, Field(ge=0)] | None = None

    @property
    def uses_timeline(self) -> bool:
        """True when a part needs the shared per-target timeline; otherwise each part is its own animation."""
        return self.loop or any(
            part.preset in {"fade-out", "slide", "colour"}
            or part.opacity is not None
            or part.back is not None
            for part in self.parts
        )

    @model_validator(mode="after")
    def _loop_parts(self) -> Self:
        if not self.loop:
            return self
        if self.replay:
            msg = "a looping animation takes no `replay`"
            raise ValueError(msg)
        for part in self.parts:
            if part.preset not in TIMELINE_CHANNELS:
                msg = f"part {part.target}: preset {part.preset!r} cannot be in a loop (use {', '.join(TIMELINE_CHANNELS)})"
                raise ValueError(msg)
        return self

    @model_validator(mode="after")
    def _timeline_parts_do_not_overlap(self) -> Self:
        if not self.uses_timeline:
            return self
        busy: dict[tuple[str, str], float] = {}
        for part in sorted(self.parts, key=lambda p: p.start):
            channel = TIMELINE_CHANNELS.get(part.preset)
            if channel is None:
                continue
            key = (part.target, channel)
            if part.start < busy.get(key, 0) - 1e-9:
                msg = f"part {part.target}: two {channel} parts overlap in time (give each a `duration`)"
                raise ValueError(msg)
            busy[key] = self.duration if part.duration is None else part.start + part.duration
        return self

    @model_validator(mode="after")
    def _parts_fit_duration(self) -> Self:
        if isinstance(self.still, float) and self.still > self.duration:
            msg = f"still: {self.still:g} s is over the total {self.duration:g} s"
            raise ValueError(msg)
        for part in self.parts:
            if part.duration is not None and part.start + part.duration > self.duration + 1e-9:
                msg = f"part {part.target}: start + duration ({part.start + part.duration:g} s) is over the total {self.duration:g} s"
                raise ValueError(msg)
            if part.start >= self.duration:
                msg = (
                    f"part {part.target}: start {part.start:g} s is not before the total {self.duration:g} s"
                )
                raise ValueError(msg)
        return self


class Asset(_Strict):
    id: Slug
    form: Form
    path: str
    label: Localized | None = None
    note: Localized | None = None  # where it is used; shown under the asset's cell in the animation section
    animated: bool = False
    animation: Animation | None = None
    dark: bool = True
    dark_path: str | None = None  # a hand-made dark master (instead of remapping the light one)
    colour_map: dict[str, str] = {}  # per-asset light colour (hex or role) -> dark colour (hex or role)
    accept_dark_look: bool = False  # the dark variant may turn the background tile from dark to light or back
    mono: bool | None = None
    max_bytes: int | None = Field(default=None, gt=0)
    safe_radius: float | None = Field(default=None, gt=0, le=0.5)

    _outlined: bool = PrivateAttr(default=False)  # the master's <text> is drawn as paths into generated/

    def mark_outlined(self) -> None:
        self._outlined = True

    @property
    def outlined(self) -> bool:
        return self._outlined

    @property
    def is_animated(self) -> bool:
        return self.animated or self.form == "animated" or self.animation is not None

    @property
    def make_mono(self) -> bool:
        if self.animation is not None:
            return False
        return self.form in MONO_DEFAULT_FORMS if self.mono is None else self.mono

    @property
    def built_path(self) -> str:
        """Where the asset lives for consumers: the master, or the SVG `build` writes for it."""
        generated = self.animation is not None or self.outlined
        return f"{GENERATED_DIR}/{self.id}.svg" if generated else self.path


class Budgets(_Strict):
    svg_bytes: int = Field(default=8192, gt=0)
    animated_svg_bytes: int = Field(default=16384, gt=0)


class Icons(_Strict):
    background_role: Slug = "paper"


class Cvd(_Strict):
    """Roles that must stay distinguishable under colour-vision deficiency (CIEDE2000 distance)."""

    groups: list[list[Slug]] = []  # empty: the default status roles plus primary
    min_delta_e: float = Field(default=10.0, gt=0)


type Treatment = Literal["normal", "stretch", "rotate", "recolour", "effects", "low-contrast", "tiny"]


class Candidate(_Strict):
    name: str = Field(min_length=1)
    chosen: bool = False
    note: Localized | None = None


class ClearSpace(_Strict):
    asset: Slug = "mark"
    fraction: float = Field(default=0.25, gt=0, le=1)  # of the mark's width, on every side
    note: Localized | None = None


class MinSize(_Strict):
    asset: Slug
    px: int = Field(gt=0)
    mm: float | None = Field(default=None, gt=0)
    note: Localized | None = None


class Rule(_Strict):
    kind: Literal["do", "dont"]
    text: Localized
    asset: Slug = "mark"
    treatment: Treatment = "normal"
    background: Slug | None = Field(
        default=None, validation_alias=AliasChoices("background", "on")
    )  # a colour role as the background of the example


class Usage(_Strict):
    clear_space: ClearSpace | None = None
    min_sizes: list[MinSize] = []
    rules: list[Rule] = []


class Download(_Strict):
    path: str  # relative to the kit directory
    label: Localized


class Section(_Strict):
    id: Slug
    title: Localized
    files: dict[
        LangCode, str
    ]  # per language a local .md or .html file; a missing language uses the default's


type DevKind = Literal["name", "mark", "lockup", "colour", "type", "image", "animation", "copy"]
type DevStatus = Literal["idea", "exploring", "candidate", "chosen", "rejected"]
DEV_KINDS: tuple[str, ...] = ("name", "mark", "lockup", "colour", "type", "image", "animation", "copy")
DEV_STATUSES: tuple[str, ...] = ("idea", "exploring", "candidate", "chosen", "rejected")
DATE_RE = r"^\d{4}-\d{2}-\d{2}$"
MAX_COMMENT = 2000

type Date = Annotated[str, StringConstraints(pattern=DATE_RE)]
type Short = Annotated[str, StringConstraints(min_length=1, max_length=80)]
type CommentText = Annotated[str, StringConstraints(min_length=1, max_length=MAX_COMMENT)]


class DevVariant(_Strict):
    """One option of a development item: an SVG in the kit, a colour set, or a text (a name, a line of copy)."""

    id: Slug
    label: Short
    author: Short
    date: Date
    path: str | None = None  # an .svg in the kit, shown on light and dark (animations play in the cell)
    colours: dict[Slug, Hex] | None = None  # a colour set: name -> #RRGGBB, shown as swatches
    text: Annotated[str, StringConstraints(min_length=1, max_length=200)] | None = None  # a name or copy line

    @model_validator(mode="after")
    def _one_source(self) -> Self:
        sources = [name for name in ("path", "colours", "text") if getattr(self, name) is not None]
        if len(sources) != 1:
            msg = f"variant {self.id!r} needs exactly one of path, colours, text (has {sources or 'none'})"
            raise ValueError(msg)
        if self.colours is not None and not self.colours:
            msg = f"variant {self.id!r}: colours must not be empty"
            raise ValueError(msg)
        return self


class DevComment(_Strict):
    """A plain-text comment: data in git, no server. `reply_to` names another comment of the same item."""

    id: Slug | None = None
    author: Short
    date: Date
    text: CommentText | Annotated[dict[str, CommentText], Field(min_length=1)]
    reply_to: Slug | None = None


class DevItem(_Strict):
    id: Slug
    title: Localized
    kind: DevKind
    status: DevStatus
    variants: list[DevVariant] = []
    comments: list[DevComment] = []
    pick: Slug | None = None  # the variant that leads (marker in the book)
    became: Slug | None = None  # a `chosen` item names the asset it became


class Development(_Strict):
    """Work in progress: ideas and options with status, variants and comments. Shown in the book's own tab."""

    items: list[DevItem] = Field(min_length=1)


SPDX_RE = r"^(LicenseRef-[A-Za-z0-9.\-]+|[A-Za-z0-9][A-Za-z0-9.\-+]*)$"

type SpdxId = Annotated[str, StringConstraints(pattern=SPDX_RE)]


class AssetLegal(_Strict):
    """A per-asset override of the kit's artwork licence."""

    artwork_license: SpdxId
    license_file: str | None = None


class Legal(_Strict):
    """Who owns the marks and under which terms the artwork may be reused (two layers: copyright and trademark)."""

    owner: str = Field(min_length=1)
    artwork_license: (
        SpdxId  # an SPDX id (`CC-BY-4.0`) or `LicenseRef-<name>` (all rights reserved, custom terms)
    )
    license_file: str | None = None  # path in the kit with the text of a `LicenseRef-` licence
    trademark: Localized | None = None  # the notice: marks of the owner, no endorsement, forks rename
    assets: dict[Slug, AssetLegal] = {}  # per-asset override, by asset id

    def licence_for(self, asset_id: str) -> tuple[str, str | None]:
        """The licence id and licence-file path that apply to one asset."""
        override = self.assets.get(asset_id)
        if override is not None:
            return override.artwork_license, override.license_file
        return self.artwork_license, self.license_file


# A voice text or word: not empty, no space at either end (a banned word or spelling becomes a Vale pattern).
type VoiceWord = Annotated[str, StringConstraints(pattern=r"^\S([\s\S]*\S)?$")]
type VoiceText = dict[LangCode, VoiceWord]
# `exports:` names that need a `voice:` block (the exporter has nothing to write without one).
VOICE_EXPORTS: tuple[str, ...] = ("vale",)


class Trait(_Strict):
    """A personality adjective with the opposite it must not slide into: "plain, not bland"."""

    is_: VoiceText = Field(alias="is")
    not_: VoiceText = Field(alias="not")


class DoDont(_Strict):
    """A writing rule as a pair of examples, per language."""

    do: VoiceText
    dont: VoiceText


class BannedWord(_Strict):
    word: VoiceWord
    use: VoiceWord | None = None  # the replacement to suggest; without it the word is only flagged


class Voice(_Strict):
    """How the brand writes. Tone stays prose (a `book.sections` file); only checkable rules live here."""

    personality: list[Trait] = []
    do_dont: list[DoDont] = []
    banned: dict[LangCode, list[BannedWord]] = {}  # per language code
    spellings: list[VoiceWord] = []  # product names exactly as written (`Example Co`, not `ExampleCo`)


class CoreValue(_Strict):
    """One brand value: a word, one line on what it means, and one behaviour ("So we ...") that shows it."""

    word: Localized
    line: Localized
    behaviour: Localized
    costs: Localized | None = None  # what is given up for it, one line


# A short list is checkable and remembered; more than five is refused. A family or standalone brand lists 3-5
# (checked in `Brand`); a kit with `extends:` lists 1-5 of its own, never the family's (inherit.py drops those).
type CoreValues = Annotated[list[CoreValue], Field(min_length=1, max_length=5)]


class Book(_Strict):
    """Optional brand-book sections of the preview page. Everything here is for the client-facing reader."""

    story: Localized | None = None  # naming rationale and story; blank line = new paragraph
    candidates: list[Candidate] = []
    usage: Usage | None = None
    downloads: list[Download] = []
    sections: list[Section] = []
    footer: bool = True  # the small "generated by" footer; set false to hide it
    audience: Literal["developer", "client"] = "developer"  # client: no footer, no developer sections
    show_development: bool = False  # the "Explorations" tab is hidden for a client book unless this is true
    development_label: Localized | None = None  # per-language name of the tab (default "Explorations")


class Brand(_Strict):
    schema_version: Literal[1] = Field(alias="schema")
    extends: str | None = Field(
        default=None, min_length=1
    )  # a family brand file, relative to this file (inherit.py)
    profile: Profile = "web"
    name: Localized
    tagline: Localized
    mission: Localized
    vision: Localized
    values: CoreValues | None = None  # schema 2: `identity.values`
    languages: list[Language] = Field(min_length=1)
    default_language: LangCode
    roles: dict[Slug, Role] = Field(min_length=1)
    pairs: list[Pair] = []
    fonts: dict[Slug, Font] = {}
    required_chars: str | None = Field(default=None, min_length=1)  # glyphs every font file must cover
    assets: list[Asset] = Field(min_length=1)
    budgets: Budgets = Budgets()
    icons: Icons = Icons()
    book: Book = Book()
    development: Development | None = None
    cvd: Cvd | None = None
    legal: Legal | None = None
    voice: Voice | None = None  # schema 2: `identity.voice`
    colour_map: dict[
        str, str
    ] = {}  # light colour (hex or role) -> dark colour (hex or role), beats the role map
    tokens: dict[
        Slug, dict[TokenName, str | int | float]
    ] = {}  # non-colour tokens: radius, spacing, sizes, weights
    # Extra export formats `build` writes (`brandforge formats` lists them); always-on ones need no entry.
    exports: list[Slug] = Field(default=[], json_schema_extra={"uniqueItems": True})
    _family_dirs: tuple[str, ...] = PrivateAttr(default=())

    @property
    def family_dirs(self) -> tuple[str, ...]:
        """Directories (relative to the kit) of the `extends:` chain; inherited files may live there."""
        return self._family_dirs

    @model_validator(mode="after")
    def _remember_family(self, info: ValidationInfo) -> Self:
        self._family_dirs = family_dirs_of(info)
        return self

    @property
    def codes(self) -> tuple[str, ...]:
        return tuple(lang.code for lang in self.languages)

    def asset_by_id(self, asset_id: str) -> Asset | None:
        return next((asset for asset in self.assets if asset.id == asset_id), None)

    def _values_problems(self) -> list[str]:
        if self.extends is None and self.values and len(self.values) < MIN_OWN_VALUES:
            return [
                (
                    f"values: {len(self.values)} item(s); a brand without `extends:` lists 3-5 "
                    "(a product kit lists 1-5 of its own)"
                )
            ]
        return []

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
        texts.update({f"assets.{asset.id}.note": asset.note for asset in self.assets})
        texts.update(
            {
                f"values[{i}].{key}": text
                for i, value in enumerate(self.values or [])
                for key, text in (
                    ("word", value.word),
                    ("line", value.line),
                    ("behaviour", value.behaviour),
                    ("costs", value.costs),
                )
            }
        )
        problems.extend(self._values_problems())
        for where, text in texts.items():
            if text is not None and set(text) != codes:
                problems.append(f"{where}: keys {sorted(text)} must equal languages {sorted(codes)}")
        problems.extend(self._book_problems(codes))
        problems.extend(self._legal_problems(codes))
        problems.extend(self._voice_problems(codes))
        problems.extend(self._development_problems(codes))
        problems.extend(
            f"tokens.{group}: the group name is taken by the generated colour and font tokens"
            for group in self.tokens
            if group in {"color", "font", "fonts"}
        )
        maps = {"colour_map": self.colour_map} | {
            f"assets.{a.id}.colour_map": a.colour_map for a in self.assets
        }
        for where, table in maps.items():
            problems.extend(
                f"{where}: {token!r} is neither a #RRGGBB colour nor a role"
                for token in (*table, *table.values())
                if not HEX_RE.match(token) and token not in self.roles
            )
        for pair in self.pairs:
            problems.extend(
                f"pairs: unknown role {role!r}" for role in (pair.fg, pair.bg) if role not in self.roles
            )
        problems.extend(self._cvd_problems())
        if self.icons.background_role not in self.roles:
            problems.append(f"icons.background_role: unknown role {self.icons.background_role!r}")
        ids = [asset.id for asset in self.assets]
        if len(set(ids)) != len(ids):
            problems.append("assets: duplicate id")
        problems.extend(self._export_problems())
        if problems:
            raise ValueError("; ".join(problems))
        return self

    def _export_problems(self) -> list[str]:
        known = ", ".join(sorted(EXPORT_NAMES)) or "none"
        problems = [
            f"exports: unknown format {name!r} (known: {known}; see `brandforge formats`)"
            for name in self.exports
            if name not in EXPORT_NAMES
        ]
        if len(set(self.exports)) != len(self.exports):
            problems.append("exports: duplicate format")
        if self.voice is None:
            problems.extend(
                f"exports: {name!r} needs a `voice:` block" for name in self.exports if name in VOICE_EXPORTS
            )
        return problems

    def _voice_problems(self, codes: set[str]) -> list[str]:
        voice = self.voice
        if voice is None:
            return []
        texts: dict[str, dict[str, str]] = {}
        for i, trait in enumerate(voice.personality):
            texts[f"voice.personality[{i}].is"] = trait.is_
            texts[f"voice.personality[{i}].not"] = trait.not_
        for i, pair in enumerate(voice.do_dont):
            texts[f"voice.do_dont[{i}].do"] = pair.do
            texts[f"voice.do_dont[{i}].dont"] = pair.dont
        problems = [
            f"{where}: keys {sorted(text)} must equal languages {sorted(codes)}"
            for where, text in texts.items()
            if set(text) != codes
        ]
        for code, words in voice.banned.items():
            if code not in codes:
                problems.append(f"voice.banned: {code!r} is not in languages")
            seen: set[str] = set()
            for entry in words:
                key = entry.word.casefold()  # the Vale rule ignores case, so `Utilize` repeats `utilize`
                if key in seen:
                    problems.append(f"voice.banned.{code}: duplicate word {entry.word!r}")
                seen.add(key)
        if len(set(voice.spellings)) != len(voice.spellings):
            problems.append("voice.spellings: duplicate spelling")
        return problems

    def _legal_problems(self, codes: set[str]) -> list[str]:
        if self.legal is None:
            return []
        problems: list[str] = []
        trademark = self.legal.trademark
        if trademark is not None and set(trademark) != codes:
            problems.append(f"legal.trademark: keys {sorted(trademark)} must equal languages {sorted(codes)}")
        problems.extend(
            f"legal.assets: unknown asset {asset_id!r}"
            for asset_id in self.legal.assets
            if self.asset_by_id(asset_id) is None
        )
        return problems

    def _development_problems(self, codes: set[str]) -> list[str]:
        if self.development is None:
            return []
        problems: list[str] = []
        items = self.development.items
        if len({item.id for item in items}) != len(items):
            problems.append("development.items: duplicate id")
        for item in items:
            where = f"development.items.{item.id}"
            if set(item.title) != codes:
                problems.append(
                    f"{where}.title: keys {sorted(item.title)} must equal languages {sorted(codes)}"
                )
            problems.extend(self._item_problems(item, where, codes))
        return problems

    def _item_problems(self, item: DevItem, where: str, codes: set[str]) -> list[str]:
        problems: list[str] = []
        variant_ids = [v.id for v in item.variants]
        if len(set(variant_ids)) != len(variant_ids):
            problems.append(f"{where}.variants: duplicate id")
        if item.pick is not None and item.pick not in variant_ids:
            problems.append(f"{where}.pick: unknown variant {item.pick!r}")
        if item.status == "chosen" and item.became is None:
            problems.append(f"{where}: a chosen item must name the asset it became (`became: <asset id>`)")
        if item.became is not None and item.status != "chosen":
            problems.append(f"{where}.became: only a chosen item names the asset it became")
        if item.became is not None and self.asset_by_id(item.became) is None:
            problems.append(f"{where}.became: unknown asset {item.became!r}")
        comment_ids = [c.id for c in item.comments if c.id is not None]
        if len(set(comment_ids)) != len(comment_ids):
            problems.append(f"{where}.comments: duplicate id")
        for index, comment in enumerate(item.comments):
            spot = f"{where}.comments[{index}]"
            if comment.reply_to is not None and comment.reply_to not in comment_ids:
                problems.append(f"{spot}.reply_to: unknown comment {comment.reply_to!r}")
            if isinstance(comment.text, dict) and set(comment.text) != codes:
                problems.append(
                    f"{spot}.text: keys {sorted(comment.text)} must equal languages {sorted(codes)}"
                )
        return problems

    def _cvd_problems(self) -> list[str]:
        if self.cvd is None:
            return []
        return [
            f"cvd.groups: unknown role {role!r}"
            for group in self.cvd.groups
            for role in group
            if role not in self.roles
        ]

    def _book_refs(self) -> list[str]:
        usage = self.book.usage
        if usage is None:
            return []
        known = {asset.id for asset in self.assets}
        refs: list[tuple[str, str]] = []
        if usage.clear_space is not None:
            refs.append(("book.usage.clear_space.asset", usage.clear_space.asset))
        refs += [("book.usage.min_sizes.asset", m.asset) for m in usage.min_sizes]
        refs += [("book.usage.rules.asset", r.asset) for r in usage.rules]
        out = [f"{where}: unknown asset {ref!r}" for where, ref in refs if ref not in known]
        out.extend(
            f"book.usage.rules.background: unknown role {r.background!r}"
            for r in usage.rules
            if r.background is not None and r.background not in self.roles
        )
        return out

    def _book_problems(self, codes: set[str]) -> list[str]:
        book = self.book
        problems: list[str] = []
        texts: dict[str, Localized | None] = {"book.story": book.story}
        for i, cand in enumerate(book.candidates):
            texts[f"book.candidates[{i}].note"] = cand.note
        usage = book.usage
        if usage is not None:
            if usage.clear_space is not None:
                texts["book.usage.clear_space.note"] = usage.clear_space.note
            texts.update({f"book.usage.min_sizes[{i}].note": m.note for i, m in enumerate(usage.min_sizes)})
            texts.update({f"book.usage.rules[{i}].text": r.text for i, r in enumerate(usage.rules)})
        texts.update({f"book.downloads[{i}].label": d.label for i, d in enumerate(book.downloads)})
        texts.update({f"book.sections.{s.id}.title": s.title for s in book.sections})
        for where, text in texts.items():
            if text is not None and set(text) != codes:
                problems.append(f"{where}: keys {sorted(text)} must equal languages {sorted(codes)}")
        problems.extend(self._book_refs())
        for section in book.sections:
            if self.default_language not in section.files:
                problems.append(f"book.sections.{section.id}.files: needs the default language")
            problems.extend(
                f"book.sections.{section.id}.files: {code!r} is not in languages"
                for code in section.files
                if code not in codes
            )
        if len({s.id for s in book.sections}) != len(book.sections):
            problems.append("book.sections: duplicate id")
        return problems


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
    msg = f"no {BRAND_FILE} in {directory} or {directory / KIT_DIR} (create one with `brandforge init`)"
    raise FileNotFoundError(msg)


def _unbool_keys(node: object) -> object:
    """YAML 1.1 reads an unquoted `on:` or `off:` key as a boolean and `2026-11-24` as a date; give both back."""
    if isinstance(node, date):
        return node.isoformat()
    if isinstance(node, dict):
        return {
            ("on" if k is True else "off" if k is False else k): _unbool_keys(v)
            for k, v in cast("dict[object, object]", node).items()
        }
    if isinstance(node, list):
        return [_unbool_keys(v) for v in cast("list[object]", node)]
    return node


def _document(text: str, where: str = "") -> dict[str, object]:
    try:
        raw: object = yaml.safe_load(text)
    except yaml.YAMLError as exc:
        raise ConfigError([f"{where}not valid YAML: {exc}"]) from exc
    if not isinstance(raw, dict):
        raise ConfigError([f"{where or 'brand.yaml: '}must be a mapping at the top level"])
    return cast("dict[str, object]", _unbool_keys(cast("dict[object, object]", raw)))


def _read_family(path: Path) -> dict[str, object]:
    """A family brand file as a document (`OSError` when it cannot be read)."""
    return _document(path.read_text(encoding="utf-8"), f"family file {path}: ")


def repo_root(directory: Path) -> Path:
    """The repository holding `directory` (the nearest parent with `.git`); without one, the parent of `directory`."""
    start = directory.resolve()
    return next((c for c in (start, *start.parents) if (c / ".git").exists()), start.parent)


def parse_brand(text: str, source: Path | None = None) -> Brand:
    """Parse brand.yaml text; `source` (the file's path) is needed to follow an `extends:` chain."""
    document = _document(text)
    context: Context = {}
    if document.get(EXTENDS_KEY) is not None:
        if source is None:
            raise ConfigError(
                [f"{EXTENDS_KEY}: a kit that extends a family file is read from its path (load_brand)"]
            )
        try:
            resolved = resolve(document, source.resolve(), repo_root(source.parent), _read_family)
        except ExtendsError as exc:
            raise ConfigError([f"{EXTENDS_KEY}: {exc}"]) from exc
        document = resolved.document
        context[FAMILY_DIRS] = resolved.family_dirs
    if problems := schema_problems(
        document
    ):  # the JSON Schema comes first: shape errors name the schema path
        raise ConfigError(problems)
    if schema_version(document) == SCHEMA_GROUPED:
        return _parse_grouped(document, context)
    try:
        return Brand.model_validate(document, context=context)
    except ValidationError as exc:
        raise ConfigError(
            [
                f"{'.'.join(str(part) for part in err['loc']) or 'brand.yaml'}: {err['msg']}"
                for err in exc.errors()
            ],
        ) from exc


# Where a schema-1 field lives in a schema-2 file, for messages of the normalised model (longest prefix first).
_V2_PATHS: tuple[tuple[str, str], ...] = (
    ("icons.background_role", "outputs.app_icons.background_role"),
    ("roles.", "tokens.colour."),
    ("tokens.", "tokens.custom."),
    ("fonts.", "tokens.type.families."),
    ("pairs", "checks.pairs"),
    ("cvd", "checks.cvd"),
    ("budgets", "checks.budgets"),
    ("colour_map", "tokens.colour_map"),
    ("required_chars", "tokens.type.required_chars"),
    ("exports", "outputs.exports"),
    *((key, f"identity.{key}") for key in ("name", "tagline", "mission", "vision", "values", "voice")),
)


def _v2_line(line: str) -> str:
    return next((new + line[len(old) :] for old, new in _V2_PATHS if line.startswith(old)), line)


def _parse_grouped(document: dict[str, object], context: Context) -> Brand:
    """Read a schema-2 document: check its own rules, normalise it, then run the shared model rules."""
    try:
        flat = NORMALISERS[SCHEMA_GROUPED](document, context)
    except ValidationError as exc:
        raise ConfigError(_problem_lines(exc)) from exc
    try:
        return Brand.model_validate(flat, context=context)
    except ValidationError as exc:
        raise ConfigError([_v2_line(line) for line in _problem_lines(exc)]) from exc


def _problem_lines(exc: ValidationError) -> list[str]:
    """One line per problem: a field error as `path: message`, a model rule's `; `-joined list split apart."""
    lines: list[str] = []
    for err in exc.errors():
        message = err["msg"].removeprefix("Value error, ")
        where = ".".join(str(part) for part in err["loc"])
        lines.extend([f"{where}: {message}"] if where else message.split("; "))
    return lines


def load_brand(kit: Path) -> Brand:
    path = kit / BRAND_FILE
    brand = parse_brand(path.read_text(encoding="utf-8"), path)
    for hook in AFTER_LOAD:
        hook(kit, brand)
    return brand
