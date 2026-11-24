"""Command line: init, check, build, preview, resolve."""

import json
from pathlib import Path
from typing import Annotated

import typer

from . import __version__
from .assets import records, resolve
from .bootstrap import bootstrap
from .build import BuildError, build
from .check import run_check
from .config import GENERATED_DIR, PREVIEW_FILE, ConfigError, find_kit, load_brand
from .fonts import embedded_size, size_text
from .preview import render_fragment, render_preview
from .report import make_report, to_dict, to_text
from .scaffold import ScaffoldError, init_kit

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
    if report.png_skipped:
        typer.echo(f"note: {report.png_skipped}", err=True)
    raise typer.Exit(EXIT_FINDINGS if check and report.stale else 0)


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
) -> None:
    """Write the brand book: one self-contained brand-book.html (no network) into brand/generated, or a fragment."""
    kit = _kit(directory)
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
            typer.echo(json.dumps({"path": None}))
        raise typer.Exit(EXIT_FINDINGS)
    if as_json:
        typer.echo(json.dumps({"path": picked.record.path, "form": picked.form, "id": picked.record.id}))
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


def main() -> None:
    app()
