import os
import shutil
import stat
import struct
import zlib
from pathlib import Path

import pytest

from brandforge.config import BRAND_FILE, Brand, load_brand
from brandforge.scaffold import init_kit

FAKE_RESVG = """#!/usr/bin/env python3
import struct, sys, zlib
args = sys.argv[1:]
width = int(args[args.index("--width") + 1])
height = int(args[args.index("--height") + 1])
source, target = args[-2], args[-1]
seed = sum(open(source, "rb").read()) % 256
raw = b"".join(b"\\x00" + bytes([seed, 0, 0, 255]) * width for _ in range(height))
def chunk(kind, data):
    body = kind + data
    return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))
png = b"\\x89PNG\\r\\n\\x1a\\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
png += chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")
open(target, "wb").write(png)
"""


REQUIRE_TOOLS = "BRANDFORGE_REQUIRE_TOOLS"  # set in CI: a missing third-party tool fails instead of skipping


def real_tool(*names: str) -> str:
    """The path of the first installed tool of `names`; skips the test (fails it in CI) when none is."""
    found = next(filter(None, map(shutil.which, names)), None)
    if found is None:
        report = pytest.fail if os.environ.get(REQUIRE_TOOLS) else pytest.skip
        report(f"{names[0]} is not installed")
    return found


@pytest.fixture
def kit(tmp_path: Path) -> Path:
    """A fresh sample kit (the `init` output) in a temp project; returns the brand/ directory."""
    init_kit(tmp_path)
    return tmp_path / "brand"


@pytest.fixture
def brand(kit: Path) -> Brand:
    return load_brand(kit)


@pytest.fixture
def fake_resvg(tmp_path: Path) -> Path:
    """A stand-in for resvg that writes a valid solid-colour PNG of the requested size."""
    script = tmp_path / "fake-resvg"
    script.write_text(FAKE_RESVG, encoding="utf-8")
    script.chmod(script.stat().st_mode | stat.S_IEXEC)
    return script


def edit_brand(kit: Path, old: str, new: str) -> None:
    """Replace one exact text in brand.yaml (the test fails when the sample no longer contains it)."""
    path = kit / BRAND_FILE
    text = path.read_text(encoding="utf-8")
    assert old in text, old
    path.write_text(text.replace(old, new, 1), encoding="utf-8")


SAMPLE_FONT_START = "    license_file: legal/OFL-Inter.txt\n"
SAMPLE_FONT_END = "      - {path: fonts/inter-semibold-subset.woff2, weight: 600}\n"


def strip_sample_font(kit: Path) -> None:
    """Drop the sample's own font file (`license_file` and `files` of `sans`): a kit without self-hosted fonts."""
    path = kit / BRAND_FILE
    text = path.read_text(encoding="utf-8")
    start = text.index(SAMPLE_FONT_START)
    end = text.index(SAMPLE_FONT_END) + len(SAMPLE_FONT_END)
    path.write_text(text[:start] + text[end:], encoding="utf-8")


def make_png(width: int, height: int) -> bytes:
    def chunk(kind: bytes, data: bytes) -> bytes:
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    raw = b"".join(b"\x00" + b"\x00\x00\x00\xff" * width for _ in range(height))
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(raw))
        + chunk(b"IEND", b"")
    )
