"""Two builds of the sample kit give no diff against `tests/golden/` (the oracle for a port).

Text files are compared byte-exact. PNG and ICO parts need the resvg version recorded in the corpus and are skipped,
with that reason, when resvg is absent or differs.
"""

import json
from pathlib import Path

import pytest

from tests.golden_corpus import (
    GOLDEN,
    KIT_NAME,
    META,
    build_sample,
    files,
    is_raster,
    raster_meta,
    resvg_version,
)

FROZEN = GOLDEN / KIT_NAME


def _diff(built: Path) -> list[str]:
    got = {name: path for name, path in files(built).items() if not is_raster(path)}
    want = {name: path for name, path in files(FROZEN).items() if not is_raster(path)}
    problems = [f"missing from the build: {name}" for name in sorted(want.keys() - got.keys())]
    problems += [f"not in the corpus: {name}" for name in sorted(got.keys() - want.keys())]
    problems += [
        f"differs: {name}"
        for name in sorted(got.keys() & want.keys())
        if got[name].read_bytes() != want[name].read_bytes()
    ]
    return problems


def test_golden_text_files_are_byte_exact(tmp_path: Path) -> None:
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
