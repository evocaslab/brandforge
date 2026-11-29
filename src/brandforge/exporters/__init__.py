"""Export formats: one module per format, one `Exporter` per module, one registry (`REGISTRY`).

An exporter turns the parsed `Brand` into files that another tool reads (DTCG tokens, a style-guide file, ...). Its
`render` is a pure function: the same brand gives the same bytes, and every path is kit-relative under `generated/`.
`always_on` exporters run on every build; the others run when `exports:` in brand.yaml names them (schema 2:
`outputs.exports`). `brandforge formats` lists the registry. A contract test (`tests/test_exporters.py`) runs over
every entry and needs a validator for each one.
"""

from collections.abc import Callable
from dataclasses import dataclass

from brandforge.config import EXPORT_NAMES, GENERATED_DIR, Brand

from . import brand_yml, design_md, dtcg, vale


class ExportError(Exception):
    """An exporter is unknown, writes outside `generated/`, or two exporters write the same path."""


@dataclass(frozen=True)
class Exporter:
    name: str  # what `exports:` lists: a lower-case slug
    spec: str  # the format's name, as its owner writes it
    spec_version: str  # the version of the spec the output targets
    url: str  # where the spec lives
    note: str  # one line: what the output holds
    outputs: tuple[str, ...]  # every kit-relative path `render` may return (under `generated/`)
    always_on: bool  # True: written on every build; False: only when `exports:` names it
    render: Callable[[Brand], dict[str, str]]  # kit-relative path -> text


REGISTRY: tuple[Exporter, ...] = (
    Exporter(
        name=dtcg.NAME,
        spec=dtcg.SPEC,
        spec_version=dtcg.SPEC_VERSION,
        url=dtcg.URL,
        note=dtcg.NOTE,
        outputs=(dtcg.OUTPUT,),
        always_on=True,
        render=dtcg.render,
    ),
    Exporter(
        name=brand_yml.NAME,
        spec=brand_yml.SPEC,
        spec_version=brand_yml.SPEC_VERSION,
        url=brand_yml.URL,
        note=brand_yml.NOTE,
        outputs=(brand_yml.OUTPUT,),
        always_on=False,
        render=brand_yml.render,
    ),
    Exporter(
        name=vale.NAME,
        spec=vale.SPEC,
        spec_version=vale.SPEC_VERSION,
        url=vale.URL,
        note=vale.NOTE,
        outputs=vale.OUTPUTS,
        always_on=False,
        render=vale.render,
    ),
    Exporter(
        name=design_md.NAME,
        spec=design_md.SPEC,
        spec_version=design_md.SPEC_VERSION,
        url=design_md.URL,
        note=design_md.NOTE,
        outputs=(design_md.OUTPUT,),
        always_on=False,
        render=design_md.render,
    ),
)

EXPORT_NAMES.extend(exporter.name for exporter in REGISTRY)


def names() -> tuple[str, ...]:
    """Every registered name, in registry order (the `exports:` enum of the JSON Schemas)."""
    return tuple(exporter.name for exporter in REGISTRY)


def by_name(name: str) -> Exporter:
    found = next((exporter for exporter in REGISTRY if exporter.name == name), None)
    if found is None:
        msg = f"unknown export format {name!r} (known: {', '.join(names()) or 'none'})"
        raise ExportError(msg)
    return found


def selected(brand: Brand) -> tuple[Exporter, ...]:
    """The always-on exporters plus the ones `exports:` names, in registry order (so the output order is fixed)."""
    for name in brand.exports:
        _ = by_name(name)
    wanted = set(brand.exports)
    return tuple(exporter for exporter in REGISTRY if exporter.always_on or exporter.name in wanted)


def _checked(exporter: Exporter, files: dict[str, str]) -> dict[str, str]:
    for path in files:
        if not path.startswith(f"{GENERATED_DIR}/") or ".." in path.split("/") or "\\" in path:
            msg = f"export {exporter.name}: {path!r} is not a path under {GENERATED_DIR}/"
            raise ExportError(msg)
        if path not in exporter.outputs:
            msg = f"export {exporter.name}: {path!r} is not one of its declared outputs"
            raise ExportError(msg)
    return files


def render_selected(brand: Brand) -> dict[str, str]:
    """Every selected exporter's files, merged; a path two exporters write is an error."""
    merged: dict[str, str] = {}
    owner: dict[str, str] = {}
    for exporter in selected(brand):
        for path, text in _checked(exporter, exporter.render(brand)).items():
            if path in merged:
                msg = f"export {exporter.name}: {path} is also written by {owner[path]}"
                raise ExportError(msg)
            merged[path] = text
            owner[path] = exporter.name
    return merged
