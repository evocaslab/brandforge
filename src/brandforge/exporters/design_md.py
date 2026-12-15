"""DESIGN.md (Google Labs, spec version `alpha`): `generated/DESIGN.md`, the design system file coding agents read.

Opt-in (`exports: [design-md]`). The file is YAML front matter (the tokens) followed by Markdown sections in the
spec's order; a section the kit has nothing for is left out. Mapping:

- `version: alpha`, `name` (the brand name), `description` (the tagline), all in the default language. The first front
  matter line is a YAML comment that says the file is generated.
- `colors`: a role with the same value in light and dark sits at the top level (mode-agnostic); the others go under
  the `light` and `dark` groups (the spec's theme-mode groups). Values are `#RRGGBB`.
- `typography`: one token per font role (`fontFamily`), plus `<role>-<weight>` (`fontFamily`, `fontWeight`) for every
  numeric weight of its self-hosted files. The fallback stack, the files and the licence are prose in `## Typography`.
- `rounded`, `spacing`, `motion`: from the `tokens:` groups named in `ROUNDED_GROUPS`, `SPACING_GROUPS` and
  `MOTION_GROUPS` (dimensions in px/em/rem; durations become `<n>ms`); a value the spec cannot type is left out.
- `components`: one per `pairs:` entry and theme, `<bg>-<fg>` (plus `<bg>-<fg>-dark` when a role differs by mode),
  with `backgroundColor`/`textColor` as token references (`{colors.<role>}` or `{colors.<mode>.<role>}`, the
  spec's dot path through a group), so the linter's contrast and orphaned-tokens rules have something to read.
- Body: Overview, Colors, Typography, Layout, Shapes, Motion, then from `voice:` "Voice & Content Strategy"
  (personality as "is, not ..."; banned words and spellings as terminology), "Components" (from `pairs:`) and
  "Do's and Don'ts".
"""

import re

import yaml

from brandforge.config import GENERATED_DIR, Brand, Font, Pair, Voice
from brandforge.svgtools import normalise_hex
from brandforge.tokens import HEADER, font_stack

NAME = "design-md"
SPEC = "DESIGN.md (Google Labs)"
SPEC_VERSION = "alpha"
URL = "https://github.com/google-labs-code/design.md/blob/main/docs/spec.md"
NOTE = "Design system file for coding agents: colour, typography and motion tokens, plus voice and do's and don'ts."
OUTPUT = f"{GENERATED_DIR}/DESIGN.md"
FORMAT_VERSION = "alpha"  # the `version:` value in the front matter

ROUNDED_GROUPS = ("rounded", "radius", "radii")
SPACING_GROUPS = ("spacing", "space")
MOTION_GROUPS = ("motion", "duration", "durations")
MODES = ("light", "dark")

_DIMENSION = re.compile(r"^-?\d+(?:\.\d+)?(?:px|em|rem)$")
_DURATION = re.compile(r"^(\d+(?:\.\d+)?)(ms|s)$")


def _colors(brand: Brand) -> dict[str, object]:
    flat: dict[str, object] = {}
    modes: dict[str, dict[str, str]] = {mode: {} for mode in MODES}
    for name, role in brand.roles.items():
        light, dark = normalise_hex(role.light), normalise_hex(role.dark)
        if light == dark:
            flat[name] = light
        else:
            modes["light"][name] = light
            modes["dark"][name] = dark
    return {**flat, **{mode: values for mode, values in modes.items() if values}}


def _numeric_weights(font: Font) -> list[int]:
    weights = {
        int(file.weight) for file in font.files if isinstance(file.weight, int) or file.weight.isdigit()
    }
    return sorted(weights)


def _typography(brand: Brand) -> dict[str, object]:
    out: dict[str, object] = {}
    for name, font in brand.fonts.items():
        out[name] = {"fontFamily": font.family}
        for weight in _numeric_weights(font):
            out[f"{name}-{weight}"] = {"fontFamily": font.family, "fontWeight": weight}
    return out


def _group(brand: Brand, names: tuple[str, ...]) -> dict[str, str | int | float]:
    """The first `tokens:` group with one of `names`, or an empty mapping."""
    empty: dict[str, str | int | float] = {}
    return next((brand.tokens[name] for name in names if name in brand.tokens), empty)


def _dimensions(brand: Brand, names: tuple[str, ...], *, numbers: bool) -> dict[str, str | int | float]:
    def typed(value: str | int | float) -> bool:  # noqa: PYI041
        if isinstance(value, str):
            return _DIMENSION.match(value) is not None
        return numbers and not isinstance(value, bool)

    return {key: value for key, value in _group(brand, names).items() if typed(value)}


def _ms(value: str) -> str | None:
    match = _DURATION.match(value)
    if match is None:
        return None
    number = float(match[1]) * (1000 if match[2] == "s" else 1)
    return f"{int(number)}ms" if number.is_integer() else f"{number:g}ms"


def _motion(brand: Brand) -> dict[str, dict[str, str]]:
    out: dict[str, dict[str, str]] = {}
    for key, value in _group(brand, MOTION_GROUPS).items():
        duration = _ms(value) if isinstance(value, str) else None
        if duration is not None:
            out[key] = {"duration": duration}
    return out


def _color_ref(brand: Brand, role: str, mode: str) -> str:
    """A token reference to `role` as `_colors` places it: top level when mode-agnostic, else in the mode group."""
    value = brand.roles[role]
    if normalise_hex(value.light) == normalise_hex(value.dark):
        return f"{{colors.{role}}}"
    return f"{{colors.{mode}.{role}}}"


def _component_rows(brand: Brand) -> dict[str, tuple[Pair, dict[str, str]]]:
    """One component per `pairs:` entry and theme, named `<bg>-<fg>` (`-dark` for the dark theme), in pair order.

    A pair whose roles are both mode-agnostic gives one component; a repeated pair is listed once.
    """
    out: dict[str, tuple[Pair, dict[str, str]]] = {}
    for pair in brand.pairs:
        for mode in MODES:
            if mode not in pair.themes:
                continue
            refs = {
                "backgroundColor": _color_ref(brand, pair.bg, mode),
                "textColor": _color_ref(brand, pair.fg, mode),
            }
            grouped = any(f"{{colors.{mode}." in ref for ref in refs.values())
            name = f"{pair.bg}-{pair.fg}" + ("-dark" if mode == "dark" and grouped else "")
            out.setdefault(name, (pair, refs))
    return out


def components(brand: Brand) -> dict[str, dict[str, str]]:
    """The `components` front matter: `backgroundColor`/`textColor` references per pair and theme."""
    return {name: refs for name, (_, refs) in _component_rows(brand).items()}


def _component_lines(brand: Brand) -> list[str]:
    rows = _component_rows(brand)
    if not rows:
        return []
    intro = (
        "Each component is a declared foreground-on-background pair; `brandforge check` holds it to the stated "
        "WCAG level. The `-dark` variant is the same pair in dark mode."
    )
    lines = [intro, ""]
    names: dict[int, list[str]] = {}
    pairs: dict[int, Pair] = {}
    for name, (pair, _) in rows.items():
        names.setdefault(id(pair), []).append(f"`{name}`")
        pairs[id(pair)] = pair
    for key, pair in pairs.items():
        use = f" {pair.use}." if pair.use else ""
        lines.append(
            f"- {', '.join(names[key])}: {pair.fg} on {pair.bg} ({pair.kind}, {pair.level.upper()}).{use}"
        )
    return lines


def front_matter(brand: Brand) -> dict[str, object]:
    """The token tree in output order; an empty category is left out."""
    lang = brand.default_language
    tree: dict[str, object] = {
        "version": FORMAT_VERSION,
        "name": brand.name[lang],
        "description": brand.tagline[lang],
        "colors": _colors(brand),
        "typography": _typography(brand),
        "rounded": _dimensions(brand, ROUNDED_GROUPS, numbers=False),
        "spacing": _dimensions(brand, SPACING_GROUPS, numbers=True),
        "motion": _motion(brand),
        "components": components(brand),
    }
    return {key: value for key, value in tree.items() if value}


def _overview(brand: Brand) -> list[str]:
    lang = brand.default_language
    return [
        f"{brand.name[lang]}: {brand.tagline[lang]}",
        "",
        f"- **Mission:** {brand.mission[lang]}",
        f"- **Vision:** {brand.vision[lang]}",
        *(
            f"- **{value.word[lang]}:** {value.line[lang]} {value.behaviour[lang]}"
            + (f" Costs: {value.costs[lang]}" if value.costs else "")
            for value in brand.values or []
        ),
    ]


def _color_lines(brand: Brand) -> list[str]:
    lang = brand.default_language
    lines = [
        "Colours are roles, not names. Use the role that matches the purpose; dark mode swaps the value.",
        "",
    ]
    for name, role in brand.roles.items():
        light, dark = normalise_hex(role.light), normalise_hex(role.dark)
        values = light if light == dark else f"{light} light, {dark} dark"
        meaning = f" {role.meaning[lang]}." if role.meaning is not None else ""
        lines.append(f"- **{name}** ({values}):{meaning}")
    return lines


def _typography_lines(brand: Brand) -> list[str]:
    lines: list[str] = []
    for name, font in brand.fonts.items():
        extra = f", licence {font.license}" if font.license else ""
        lines.append(f"- **{name}**: {font.family}{extra}. CSS stack: `{font_stack(font)}`.")
        lines.extend(
            f"  - File `{file.path}` (weight {file.weight}, {file.style}), relative to the brand kit."
            for file in font.files
        )
    return lines


def _token_lines(values: dict[str, str | int | float]) -> list[str]:
    return [f"- `{key}`: {value}" for key, value in values.items()]


def _motion_lines(values: dict[str, dict[str, str]]) -> list[str]:
    if not values:
        return []
    lines = ["Honor `prefers-reduced-motion`: without motion, show the end state at once.", ""]
    lines.extend(f"- `{key}`: {value['duration']}" for key, value in values.items())
    return lines


def _quoted(words: list[str]) -> str:
    return ", ".join(f'"{word}"' for word in words)


def _voice_lines(brand: Brand, voice: Voice) -> list[str]:
    lang = brand.default_language
    lines: list[str] = []
    if voice.personality:
        traits = "; ".join(f"{trait.is_[lang]}, not {trait.not_[lang]}" for trait in voice.personality)
        lines.append(f"- **Tone of voice:** {traits}.")
    if voice.spellings:
        lines.append(f"- **Terminology:** write product names exactly as {_quoted(voice.spellings)}.")
    for code in brand.codes:
        entries = voice.banned.get(code, [])
        if entries:
            words = "; ".join(
                f'"{entry.word}" (use "{entry.use}")' if entry.use else f'"{entry.word}"' for entry in entries
            )
            lines.append(f"- **Banned words ({code}):** {words}.")
    return lines


def _do_dont_lines(brand: Brand, voice: Voice) -> list[str]:
    lang = brand.default_language
    lines: list[str] = []
    for rule in voice.do_dont:
        lines.extend((f"- Do: {rule.do[lang]}", f"- Don't: {rule.dont[lang]}"))
    return lines


def sections(brand: Brand) -> list[tuple[str, list[str]]]:
    """The body sections (heading, lines) in the spec's order; an empty one is left out."""
    out: list[tuple[str, list[str]]] = [
        ("Overview", _overview(brand)),
        ("Colors", _color_lines(brand)),
        ("Typography", _typography_lines(brand)),
        ("Layout", _token_lines(_dimensions(brand, SPACING_GROUPS, numbers=True))),
        ("Shapes", _token_lines(_dimensions(brand, ROUNDED_GROUPS, numbers=False))),
        ("Motion", _motion_lines(_motion(brand))),
    ]
    voice = brand.voice
    if voice is not None:
        out.append(("Voice & Content Strategy", _voice_lines(brand, voice)))
    out.append(("Components", _component_lines(brand)))
    if voice is not None:
        out.append(("Do's and Don'ts", _do_dont_lines(brand, voice)))
    return [(heading, lines) for heading, lines in out if lines]


def render(brand: Brand) -> dict[str, str]:
    tree = front_matter(brand)
    tokens = yaml.safe_dump(tree, sort_keys=False, allow_unicode=True, width=1000, default_flow_style=False)
    parts = [f"---\n# {HEADER} Format: DESIGN.md ({SPEC_VERSION}).\n{tokens}---\n"]
    parts.extend(f"\n## {heading}\n\n" + "\n".join(lines) + "\n" for heading, lines in sections(brand))
    return {OUTPUT: "".join(parts)}
