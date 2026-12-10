"""The generated manifest records the brandforge version; a build after an upgrade lists the new files."""

import json
from pathlib import Path

from typer.testing import CliRunner

from brandforge import __version__
from brandforge.build import MANIFEST_FILE, build
from brandforge.cli import app
from brandforge.config import Brand

NEW = "generated/terminal.json"


def _as_older_build(kit: Path) -> None:
    """Make the output look like one of a brandforge that had no version and did not write NEW."""
    path = kit / MANIFEST_FILE
    data = json.loads(path.read_text(encoding="utf-8"))
    del data["version"]
    data["files"] = [entry for entry in data["files"] if entry["path"] != NEW]
    path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
    (kit / NEW).unlink()


def test_manifest_records_the_version_and_a_same_version_build_reports_nothing(
    kit: Path, brand: Brand
) -> None:
    first = build(kit, brand, resvg_finder=lambda: None)
    assert (first.upgraded_from, first.new) == (None, [])
    assert json.loads((kit / MANIFEST_FILE).read_text(encoding="utf-8"))["version"] == __version__
    again = build(kit, brand, resvg_finder=lambda: None)
    assert (again.upgraded_from, again.new, again.written) == (None, [], [])


def test_a_build_after_an_upgrade_lists_the_new_files_once(kit: Path, brand: Brand, fake_resvg: Path) -> None:
    finder = str(fake_resvg)
    _ = build(kit, brand, resvg_finder=lambda: finder)
    _as_older_build(kit)
    upgraded = build(kit, brand, resvg_finder=lambda: finder)
    assert (upgraded.upgraded_from, upgraded.new) == ("an earlier version", [NEW])
    assert build(kit, brand, resvg_finder=lambda: finder).upgraded_from is None


def test_cli_says_which_files_are_new(kit: Path) -> None:
    runner = CliRunner()
    assert runner.invoke(app, ["build", str(kit)]).exit_code == 0
    _as_older_build(kit)
    output = runner.invoke(app, ["build", str(kit)]).output
    assert f"from brandforge an earlier version, this is {__version__}" in output
    assert f"new {NEW}\n" in output
