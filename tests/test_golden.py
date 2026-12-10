"""Two builds of the sample kit give no diff against `tests/golden/` (the oracle for a port).

Text files are compared byte-exact. PNG and ICO parts need the resvg version recorded in the corpus and are skipped,
with that reason, when resvg is absent or differs.
"""

import json
import re
from pathlib import Path

import pytest
from typer.testing import CliRunner

from brandforge.cli import app
from tests.golden_corpus import (
    GOLDEN,
    KIT_NAME,
    META,
    SCHEMA_2,
    build_sample,
    files,
    is_raster,
    migrated_sample,
    raster_meta,
    resvg_version,
)

FROZEN = GOLDEN / KIT_NAME


def _frozen_bytes(path: Path) -> bytes:
    """The file as compared: the manifest's brandforge version is not part of the corpus (a release changes it)."""
    data = path.read_bytes()
    if path.name != "manifest.json":
        return data
    return re.sub(rb'"version": "[^"]*"', b'"version": "-"', data)


def _diff(built: Path) -> list[str]:
    got = {name: path for name, path in files(built).items() if not is_raster(path)}
    want = {name: path for name, path in files(FROZEN).items() if not is_raster(path)}
    problems = [f"missing from the build: {name}" for name in sorted(want.keys() - got.keys())]
    problems += [f"not in the corpus: {name}" for name in sorted(got.keys() - want.keys())]
    problems += [
        f"differs: {name}"
        for name in sorted(got.keys() & want.keys())
        if _frozen_bytes(got[name]) != _frozen_bytes(want[name])
    ]
    return problems


def _require_corpus_resvg() -> None:
    """Skip when resvg is absent or differs: the book lists the PNG downloads only when resvg built them."""
    meta = json.loads(META.read_text(encoding="utf-8"))
    version = resvg_version()
    if version != meta["resvg"]:
        pytest.skip(f"golden text files need the corpus resvg ({meta['resvg']}); this machine has {version}")


def test_golden_text_files_are_byte_exact(tmp_path: Path) -> None:
    _require_corpus_resvg()
    first = build_sample(tmp_path / "a")
    second = build_sample(tmp_path / "b")
    assert _diff(first) == [], "run `just q-golden-refresh` if the change is intended"
    assert _diff(second) == []


def test_golden_corpus_covers_the_sample_kit() -> None:
    meta = json.loads(META.read_text(encoding="utf-8"))
    names = set(files(FROZEN))
    assert {"brand.yaml", "generated/tokens.css", "generated/tokens.json", "generated/manifest.json"} <= names
    assert set(meta["png_rgba_sha256"]) == {n for n in names if n.endswith(".png")}
    assert set(meta["ico"]) == {n for n in names if n.endswith(".ico")}
    assert meta["resvg"]


def test_golden_schema_2_file_of_the_sample_kit(tmp_path: Path) -> None:
    """The sample kit migrated to schema 2 is frozen, and the build from it equals the schema-1 build."""
    assert migrated_sample(tmp_path) == SCHEMA_2.read_text(encoding="utf-8"), "run `just q-golden-refresh`"
    assert CliRunner().invoke(app, ["build", str(tmp_path)]).exit_code == 0
    built = tmp_path / "brand" / "generated"
    for name, path in files(FROZEN / "generated").items():
        if not is_raster(path) and name != "brand-book.html":  # the book is not built by `build`
            assert _frozen_bytes(built / name) == _frozen_bytes(path), name


def test_golden_png_and_ico(tmp_path: Path) -> None:
    meta = json.loads(META.read_text(encoding="utf-8"))
    version = resvg_version()
    if version is None:
        pytest.skip("PNG/ICO golden parts skipped: resvg is absent")
    if version != meta["resvg"]:
        pytest.skip(
            f"PNG/ICO golden parts skipped: resvg is {version}, the corpus was made with {meta['resvg']}"
        )
    built = build_sample(tmp_path)
    got = raster_meta(built, version)
    assert got["png_rgba_sha256"] == meta["png_rgba_sha256"]
    assert got["ico"] == meta["ico"]
    # the committed PNG and ICO files are the ones the metadata describes
    assert raster_meta(FROZEN, version) == meta
