"""Command line: init, check, build, preview, resolve."""

import json
from collections.abc import Callable
from pathlib import Path
from typing import Annotated

import typer

from . import __version__, devedit, exporters
from .agenthelp import AGENT_HELP
from .assets import records, resolve
from .bootstrap import bootstrap
from .build import BuildError, build
from .check import run_check
from .config import (
    DEV_KINDS,
    DEV_STATUSES,
    GENERATED_DIR,
    PREVIEW_FILE,
    ConfigError,
    find_kit,
    load_brand,
)
from .folio import render_folio, write_folio
from .fonts import embedded_size, size_text
from .jsonout import JSON_SCHEMA_VERSION
from .migrate import MigrateError, migrate
from .preview import render_fragment, render_preview
from .report import make_report, to_dict, to_text
from .scaffold import ScaffoldError, init_kit
from .sheet import write_sheets

EXIT_FINDINGS = 1
EXIT_USAGE = 2

app = typer.Typer(
    add_completion=False,
    no_args_is_help=True,
    help="Check and build the brand files of an app from brand.yaml and its master SVGs.",
)

DirArg = Annotated[Path, typer.Argument(help="The project directory (or the brand/ directory itself).")]


def _fail(message: str, code: int = EXIT_USAGE) -> typer.Exit:
    typer.echo(f"brandforge: {message}", err=True)
    return typer.Exit(code)


def _version(*, value: bool) -> None:
    if value:
        typer.echo(f"brandforge {__version__}")
        raise typer.Exit


@app.callback()
def _main(
    *,
    version: Annotated[
        bool, typer.Option("--version", callback=_version, is_eager=True, help="Show the version.")
    ] = False,
) -> None:
    _ = version


def _kit(directory: Path) -> Path:
    try:
        return find_kit(directory)
    except FileNotFoundError as exc:
        raise _fail(str(exc)) from exc


@app.command("init")
def init_command(
    directory: DirArg,
    *,
    force: Annotated[bool, typer.Option(help="Overwrite an existing brand/ kit.")] = False,
    from_dir: Annotated[
        Path | None,
        typer.Option(
            "--from", help="Bootstrap from the brand assets of an existing app (favicon, logo, manifest)."
        ),
    ] = None,
) -> None:
    """Create brand/ with a sample brand.yaml and master SVG slots (or guessed from an app with --from)."""
    try:
        if from_dir is not None:
            guess = bootstrap(from_dir, directory, force=force)
            written = guess.written
        else:
            guess = None
            written = init_kit(directory, force=force)
    except (ScaffoldError, OSError) as exc:
        raise _fail(str(exc)) from exc
    for path in written:
        typer.echo(f"created {path}")
    if guess is not None:
        typer.echo("guessed:")
        for note in guess.notes:
            typer.echo(f"  {note}")
    typer.echo(
        "next: edit brand/brand.yaml and the SVGs in brand/masters, then `brandforge check` and `brandforge build`"
    )


@app.command("check")
def check_command(
    directory: DirArg,
    *,
    as_json: Annotated[bool, typer.Option("--json", help="Print the report as JSON.")] = False,
    strict: Annotated[bool, typer.Option(help="Treat warnings as failures.")] = False,
) -> None:
    """Validate brand.yaml and the masters. Exit 0 ok, 1 findings, 2 no kit or bad usage."""
    kit = _kit(directory)
    report = run_check(kit)
    code = report.exit_code(strict=strict)
    if as_json:
        typer.echo(report.to_json(strict=strict))
    else:
        for finding in report.findings:
            where = f" [{finding.where}]" if finding.where else ""
            typer.echo(f"{finding.severity.upper():7} {finding.code}{where}: {finding.message}")
        typer.echo(f"{len(report.errors)} error(s), {len(report.warnings)} warning(s)")
    raise typer.Exit(code)


@app.command("build")
def build_command(
    directory: DirArg,
    *,
    check: Annotated[
        bool, typer.Option("--check", help="Change nothing; exit 1 when files are stale.")
    ] = False,
) -> None:
    """Write tokens, variants, favicon and PNG/ICO files into brand/generated."""
    kit = _kit(directory)
    try:
        brand = load_brand(kit)
        report = build(kit, brand, dry=check)
    except (ConfigError, BuildError) as exc:
        raise _fail(str(exc), EXIT_FINDINGS) from exc
    if check:
        for rel in report.stale:
            typer.echo(f"stale {rel}")
        typer.echo(f"{len(report.stale)} stale, {len(report.unchanged)} up to date")
    else:
        for rel in report.written:
            typer.echo(f"wrote {rel}")
        for rel in report.removed:
            typer.echo(f"removed {rel}")
        typer.echo(
            f"{len(report.written)} written, {len(report.unchanged)} unchanged, {len(report.removed)} removed"
        )
    if report.upgraded_from is not None:
        typer.echo(
            f"upgraded: the previous output is from brandforge {report.upgraded_from}, this is {__version__}; "
            f"{len(report.new)} new generated file(s)"
        )
        for rel in report.new:
            typer.echo(f"new {rel}")
    if report.png_skipped:
        typer.echo(f"note: {report.png_skipped}", err=True)
    raise typer.Exit(EXIT_FINDINGS if check and report.stale else 0)


@app.command("frames")
def frames_command(
    directory: DirArg,
    *,
    out: Annotated[
        Path, typer.Option("--out", help="Folder for the sheets, one <asset id>.html each.")
    ] = Path("brandforge-frames"),
    count: Annotated[int, typer.Option("--count", min=2, max=60, help="Frames per sheet.")] = 12,
) -> None:
    """Write one frame sheet per animation: frames at even times and the still frame, to review motion."""
    kit = _kit(directory)
    try:
        written, unchanged = write_sheets(kit, load_brand(kit), out, count)
    except (ConfigError, BuildError) as exc:
        raise _fail(str(exc), EXIT_FINDINGS) from exc
    for path in written:
        typer.echo(f"wrote {path}")
    typer.echo(f"{len(written)} written, {len(unchanged)} unchanged")


@app.command("book")
def book_command(
    directory: DirArg,
    fragment: Annotated[
        Path | None,
        typer.Option(
            "--fragment",
            help="Write an embeddable <section class=bk-book> fragment (scoped CSS, no script) to this file.",
        ),
    ] = None,
    out: Annotated[
        Path | None,
        typer.Option(
            "--out", help="Write the standalone page here instead of brand/generated/brand-book.html."
        ),
    ] = None,
    lang_attr: Annotated[
        str, typer.Option("--lang-attr", help="Host attribute that carries the language (fragment).")
    ] = "lang",
    theme_attr: Annotated[
        str, typer.Option("--theme-attr", help="Host attribute that carries light or dark (fragment).")
    ] = "data-theme",
    folio_dir: Annotated[
        Path | None,
        typer.Option(
            "--folio",
            help="Write a folio fragment pair (<id>.fragment.html/.json, <id>.tokens.css) into this page folder.",
        ),
    ] = None,
    frag_id: Annotated[str, typer.Option("--id", help="Fragment id and id prefix (folio).")] = "brand",
) -> None:
    """Write the brand book: one self-contained brand-book.html (no network) into brand/generated, or a fragment."""
    kit = _kit(directory)
    if folio_dir is not None:
        _book_folio(kit, folio_dir, frag_id)
        return
    try:
        brand = load_brand(kit)
        if fragment is not None:
            html = render_fragment(kit, brand, lang_attr=lang_attr, theme_attr=theme_attr)
        else:
            html = render_preview(kit, brand)
    except ValueError as exc:
        raise _fail(str(exc)) from exc
    except (ConfigError, BuildError) as exc:
        raise _fail(str(exc), EXIT_FINDINGS) from exc
    if fragment is not None:
        fragment.parent.mkdir(parents=True, exist_ok=True)
        if not fragment.exists() or fragment.read_text(encoding="utf-8") != html:
            fragment.write_text(html, encoding="utf-8")
        typer.echo(f"wrote {fragment}")
        return
    target = out or kit / GENERATED_DIR / PREVIEW_FILE
    target.parent.mkdir(parents=True, exist_ok=True)
    if not target.exists() or target.read_text(encoding="utf-8") != html:
        target.write_text(html, encoding="utf-8")
    count, size = embedded_size(kit, brand)
    note = f" (fonts embedded as base64: {size_text(count, size)})" if count else ""
    typer.echo(f"wrote {target}{note}")


def _book_folio(kit: Path, folio_dir: Path, frag_id: str) -> None:
    try:
        result = render_folio(kit, load_brand(kit), folio_dir, frag_id)
    except ValueError as exc:
        raise _fail(str(exc)) from exc
    except (ConfigError, BuildError) as exc:
        raise _fail(str(exc), EXIT_FINDINGS) from exc
    written = write_folio(result, folio_dir)
    for rel in written:
        typer.echo(f"wrote {folio_dir / rel}")
    typer.echo(f"{len(written)} written, {len(result.files) - len(written)} unchanged")
    for note in result.notes:
        typer.echo(f"note: {note}", err=True)


# `preview` is the old name of `book`; kept as a hidden alias so existing scripts keep working.
_ = app.command("preview", hidden=True)(book_command)


@app.command("resolve")
def resolve_command(
    form: Annotated[
        str, typer.Argument(help="mark, small-mark, circle-safe, still, animated, maskable, mono, favicon")
    ],
    size: Annotated[int, typer.Argument(min=1, help="Display size in px.")],
    theme: Annotated[str, typer.Argument(help="light or dark")],
    *,
    reduced_motion: Annotated[
        bool, typer.Option("--reduced-motion", help="The user asks for less motion.")
    ] = False,
    directory: Annotated[Path, typer.Option("--dir", help="The project directory.")] = Path(),
    as_json: Annotated[bool, typer.Option("--json", help="Print JSON.")] = False,
) -> None:
    """Print the kit-relative path of the asset to show. Exit 1 when nothing fits."""
    kit = _kit(directory)
    try:
        brand = load_brand(kit)
    except ConfigError as exc:
        raise _fail(str(exc)) from exc
    picked = resolve(records(brand), form, size, theme, reduced_motion=reduced_motion)
    if picked is None:
        if as_json:
            typer.echo(json.dumps({"schema_version": JSON_SCHEMA_VERSION, "path": None}))
        raise typer.Exit(EXIT_FINDINGS)
    if as_json:
        document = {
            "schema_version": JSON_SCHEMA_VERSION,
            "path": picked.record.path,
            "form": picked.form,
            "id": picked.record.id,
        }
        typer.echo(json.dumps(document))
    else:
        typer.echo(picked.record.path)


@app.command("report")
def report_command(
    registry: Annotated[Path, typer.Argument(help="An HQ registry directory, or one registry YAML file.")],
    *,
    repos_root: Annotated[
        Path | None,
        typer.Option(help="Where the clones live: <root>/<owner>/<repo> (default: repos/ of the HQ)."),
    ] = None,
    as_json: Annotated[bool, typer.Option("--json", help="Print JSON instead of text.")] = False,
) -> None:
    """Read-only: which repos of the registry have a brand kit, and its status."""
    try:
        items = make_report(registry, repos_root)
    except (FileNotFoundError, OSError) as exc:
        raise _fail(str(exc)) from exc
    if as_json:
        typer.echo(json.dumps(to_dict(items), indent=2, ensure_ascii=False))
    else:
        typer.echo(to_text(items))


dev_app = typer.Typer(
    no_args_is_help=True,
    help='Edit the `development:` block of brand.yaml (the book\'s "Explorations" tab) in one command.',
)
app.add_typer(dev_app, name="dev")

ItemArg = Annotated[str, typer.Argument(help="The development item id.")]
WhenOpt = Annotated[str | None, typer.Option("--date", help="YYYY-MM-DD (default: today).")]


def _dev_call(action: Callable[[], None]) -> None:
    try:
        action()
    except (devedit.DevEditError, ConfigError, OSError) as exc:
        raise _fail(str(exc), EXIT_FINDINGS) from exc


@dev_app.command("add-item")
def dev_add_item(
    directory: DirArg,
    item_id: ItemArg,
    *,
    kind: Annotated[str, typer.Option(help=f"One of: {', '.join(DEV_KINDS)}.")],
    title: Annotated[str, typer.Option(help="The title; the same text is used for every language.")],
    status: Annotated[str, typer.Option(help=f"One of: {', '.join(DEV_STATUSES)}.")] = "idea",
) -> None:
    """Add an item (a thing in development) with no variants and no comments yet."""
    kit = _kit(directory)
    codes = load_brand(kit).codes
    _dev_call(lambda: devedit.add_item(kit, item_id, kind=kind, title=title, status=status, codes=codes))
    typer.echo(f"added item {item_id}")


@dev_app.command("add-variant")
def dev_add_variant(
    directory: DirArg,
    item_id: ItemArg,
    variant_id: Annotated[str, typer.Argument(help="The new variant id (lower-case slug).")],
    *,
    label: Annotated[str, typer.Option(help="Short label.")],
    author: Annotated[str, typer.Option(help="Who made it.")],
    path: Annotated[str | None, typer.Option(help="An .svg in the kit (relative path).")] = None,
    colours: Annotated[str | None, typer.Option(help="A colour set: name=#RRGGBB,name=#RRGGBB")] = None,
    text: Annotated[str | None, typer.Option(help="A name or a line of copy.")] = None,
    when: WhenOpt = None,
    pick: Annotated[bool, typer.Option("--pick", help="Mark it as the leading variant.")] = False,
) -> None:
    """Add a variant to an item: exactly one of --path, --colours, --text."""
    kit = _kit(directory)
    given = [(k, v) for k, v in (("path", path), ("colours", colours), ("text", text)) if v is not None]
    if len(given) != 1:
        msg = "give exactly one of --path, --colours, --text"
        raise _fail(msg)
    key, value = given[0]
    source: object = value
    if key == "colours":
        pairs = [part.split("=", maxsplit=1) for part in str(value).split(",") if part.strip()]
        if any(len(pair) != 2 for pair in pairs):
            msg = "--colours wants name=#RRGGBB pairs separated by commas"
            raise _fail(msg)
        source = {name.strip(): hex_.strip() for name, hex_ in pairs}
    _dev_call(
        lambda: devedit.add_variant(
            kit, item_id, variant_id, label=label, author=author, source=(key, source), when=when, pick=pick
        )
    )
    typer.echo(f"added variant {variant_id} to {item_id}")


@dev_app.command("comment")
def dev_comment(
    directory: DirArg,
    item_id: ItemArg,
    *,
    author: Annotated[str, typer.Option(help="Who writes it.")],
    text: Annotated[str, typer.Option(help="Plain text, at most 2000 characters.")],
    reply_to: Annotated[str | None, typer.Option(help="The id of the comment this answers.")] = None,
    when: WhenOpt = None,
) -> None:
    """Add a comment to an item; prints the new comment's id."""
    kit = _kit(directory)
    made: list[str] = []
    _dev_call(
        lambda: made.append(
            devedit.add_comment(kit, item_id, author=author, text=text, reply_to=reply_to, when=when)
        )
    )
    typer.echo(f"added comment {made[0]} to {item_id}")


@dev_app.command("set-status")
def dev_set_status(
    directory: DirArg,
    item_id: ItemArg,
    status: Annotated[str, typer.Argument(help=f"One of: {', '.join(DEV_STATUSES)}.")],
    *,
    became: Annotated[str | None, typer.Option(help="For `chosen`: the asset id it became.")] = None,
) -> None:
    """Set an item's status; `chosen` needs --became <asset id> unless the item already has it."""
    kit = _kit(directory)
    _dev_call(lambda: devedit.set_status(kit, item_id, status, became=became))
    typer.echo(f"{item_id} is now {status}")


@app.command("migrate")
def migrate_command(
    directory: DirArg,
    *,
    dry_run: Annotated[
        bool, typer.Option("--dry-run", help="Show what would change; write nothing.")
    ] = False,
    as_json: Annotated[bool, typer.Option("--json", help="Print the result as JSON.")] = False,
) -> None:
    """Rewrite brand.yaml from schema 1 to the grouped schema 2 (pre-release). Exit 0 ok, 1 not migratable, 2 no kit."""
    kit = _kit(directory)
    try:
        result = migrate(kit, dry_run=dry_run)
    except MigrateError as exc:
        raise _fail(str(exc), EXIT_FINDINGS) from exc
    if as_json:
        typer.echo(
            json.dumps(
                {
                    "schema_version": JSON_SCHEMA_VERSION,
                    "file": str(result.path),
                    "from": 2 if result.already else 1,
                    "to": 2,
                    "already_schema_2": result.already,
                    "dry_run": dry_run,
                    "written": result.written,
                    "diff": result.diff(),
                },
                indent=2,
                ensure_ascii=False,
            )
        )
        return
    if result.already:
        typer.echo(f"{result.path} is already schema 2; nothing to do")
    elif dry_run:
        typer.echo(result.diff())
        typer.echo(f"dry run: {result.path} would become schema 2 (nothing written)")
    else:
        typer.echo(
            f"migrated {result.path} to schema 2 (pre-release); comments were not carried over, see git"
        )


@app.command("formats")
def formats_command(
    *,
    as_json: Annotated[bool, typer.Option("--json", help="Print JSON.")] = False,
) -> None:
    """List the export formats: spec and version, always on or opt-in (`exports:` in brand.yaml), outputs."""
    registry = exporters.REGISTRY
    if as_json:
        rows = [
            {
                "name": e.name,
                "spec": e.spec,
                "spec_version": e.spec_version,
                "url": e.url,
                "always_on": e.always_on,
                "outputs": list(e.outputs),
                "note": e.note,
            }
            for e in registry
        ]
        document = {"schema_version": JSON_SCHEMA_VERSION, "formats": rows}
        typer.echo(json.dumps(document, indent=2, ensure_ascii=False))
        return
    for e in registry:
        mode = "always on" if e.always_on else "opt-in"
        typer.echo(f"{e.name}  {mode}  {e.spec} {e.spec_version}")
        typer.echo(f"  outputs: {', '.join(e.outputs)}")
        typer.echo(f"  {e.note}")
        typer.echo(f"  {e.url}")
    opt_in = sum(not e.always_on for e in registry)
    typer.echo(f"{len(registry)} format(s), {opt_in} opt-in (list them under `exports:` in brand.yaml)")


@app.command("agent-help")
def agent_help_command() -> None:
    """Print a plain-text page for AI agents: commands, flags, exit codes, the JSON shapes."""
    typer.echo(AGENT_HELP.format(json_schema_version=JSON_SCHEMA_VERSION), nl=False)


def main() -> None:
    app()
