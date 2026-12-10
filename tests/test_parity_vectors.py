"""The committed Rust parity vectors are what the Python reference computes now."""

import tomllib

import pytest

from tests import parity_vectors

RENDERED = parity_vectors.render()


@pytest.mark.parametrize("name", sorted(RENDERED))
def test_vector_file_is_current(name: str) -> None:
    committed = (parity_vectors.DATA / name).read_text(encoding="utf-8")
    assert committed == RENDERED[name], "run: uv run python -m tests.parity_vectors"


def test_crate_and_package_versions_match() -> None:
    root = parity_vectors.ROOT
    package = tomllib.loads((root / "pyproject.toml").read_text(encoding="utf-8"))["project"]["version"]
    crate = tomllib.loads((root / "crates/brandforge/Cargo.toml").read_text(encoding="utf-8"))["package"]
    assert crate["version"] == package
