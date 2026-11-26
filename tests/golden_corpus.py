"""The golden corpus: build the sample kit and compare it with `tests/golden/`.

Text files are frozen byte-exact. PNG files are committed too, but the comparison uses a hash of the decoded RGBA
pixels (so a different zlib level does not matter, a different pixel does). ICO files are frozen as their directory
entries plus a hash of each embedded image. `tests/golden/sample-kit.meta.json` records the resvg version used.
Refresh with `just q-golden-refresh`; a port to another language must reproduce the same corpus.
"""

import hashlib
import json
import struct
import subprocess
import zlib
from pathlib import Path

from typer.testing import CliRunner

from evocaslab_brandkit.build import find_resvg
from evocaslab_brandkit.cli import app

GOLDEN = Path(__file__).parent / "golden"
KIT_NAME = "sample-kit"
META = GOLDEN / f"{KIT_NAME}.meta.json"
# The sample kit's brand.yaml after `brandkit migrate`.
SCHEMA_2 = GOLDEN / f"{KIT_NAME}.schema-2.brand.yaml"
FRAGMENT = "brand-book-fragment.html"
PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"


def resvg_version() -> str | None:
    """The version string of the resvg that `build` would use, or None when there is none."""
    binary = find_resvg()
    if binary is None:
        return None
    done = subprocess.run([binary, "--version"], capture_output=True, text=True, check=True, timeout=30)
    return done.stdout.strip()


def build_sample(root: Path) -> Path:
    """`init`, `build`, `book` and `book --fragment` in `root`; returns `<root>/brand`."""
    runner = CliRunner()
    for args in (
        ["init", str(root)],
        ["build", str(root)],
        ["book", str(root)],
        ["book", str(root), "--fragment", str(root / "brand" / FRAGMENT)],
    ):
        result = runner.invoke(app, args)
        assert result.exit_code == 0, (args, result.output)
    return root / "brand"


def migrated_sample(root: Path) -> str:
    """`init` then `migrate` in `root`; the resulting schema-2 brand.yaml."""
    runner = CliRunner()
    for args in (["init", str(root)], ["migrate", str(root)]):
        result = runner.invoke(app, args)
        assert result.exit_code == 0, (args, result.output)
    return (root / "brand" / "brand.yaml").read_text(encoding="utf-8")


def is_raster(path: Path) -> bool:
    return path.suffix in {".png", ".ico"}


def files(base: Path) -> dict[str, Path]:
    """Every file below `base`, by POSIX relative path."""
    return {p.relative_to(base).as_posix(): p for p in sorted(base.rglob("*")) if p.is_file()}


def png_rgba_hash(data: bytes) -> str:
    """SHA-256 of `<width>x<height>` and a newline, then the decoded 8-bit RGBA pixels of a non-interlaced PNG."""
    assert data[:8] == PNG_SIGNATURE
    pos = 8
    idat = b""
    width = height = 0
    while pos < len(data):
        (length,) = struct.unpack(">I", data[pos : pos + 4])
        kind = data[pos + 4 : pos + 8]
        body = data[pos + 8 : pos + 8 + length]
        pos += 12 + length
        if kind == b"IHDR":
            width, height, depth, colour, _, _, interlace = struct.unpack(">IIBBBBB", body)
            assert (depth, colour, interlace) == (8, 6, 0), "only 8-bit RGBA, not interlaced"
        elif kind == b"IDAT":
            idat += body
    stride = width * 4
    raw = zlib.decompress(idat)
    rows: list[bytes] = []
    prev = bytes(stride)
    for y in range(height):
        start = y * (stride + 1)
        ftype = raw[start]
        line = bytearray(raw[start + 1 : start + 1 + stride])
        for i in range(stride):
            left = line[i - 4] if i >= 4 else 0
            up = prev[i]
            upleft = prev[i - 4] if i >= 4 else 0
            line[i] = (line[i] + _predict(ftype, left, up, upleft)) & 0xFF
        prev = bytes(line)
        rows.append(prev)
    digest = hashlib.sha256(f"{width}x{height}\n".encode())
    for row in rows:
        digest.update(row)
    return digest.hexdigest()


def _predict(ftype: int, left: int, up: int, upleft: int) -> int:
    if ftype == 0:
        return 0
    if ftype == 1:
        return left
    if ftype == 2:
        return up
    if ftype == 3:
        return (left + up) // 2
    estimate = left + up - upleft
    dist = (abs(estimate - left), abs(estimate - up), abs(estimate - upleft))
    if dist[0] <= dist[1] and dist[0] <= dist[2]:
        return left
    return up if dist[1] <= dist[2] else upleft


def ico_entries(data: bytes) -> list[dict[str, int | str]]:
    """Directory entries of an ICO plus the SHA-256 of each embedded image."""
    assert data[:4] == b"\x00\x00\x01\x00"
    (count,) = struct.unpack("<H", data[4:6])
    entries: list[dict[str, int | str]] = []
    for i in range(count):
        width, height, colours, _, planes, bpp, size, offset = struct.unpack(
            "<BBBBHHII", data[6 + 16 * i : 22 + 16 * i]
        )
        image = data[offset : offset + size]
        entries.append(
            {
                "width": width or 256,
                "height": height or 256,
                "colours": colours,
                "planes": planes,
                "bpp": bpp,
                "bytes": size,
                "sha256": hashlib.sha256(image).hexdigest(),
            }
        )
    return entries


def raster_meta(base: Path, version: str) -> dict[str, object]:
    """The metadata frozen for PNG and ICO files."""
    png = {
        name: png_rgba_hash(path.read_bytes()) for name, path in files(base).items() if name.endswith(".png")
    }
    ico = {
        name: ico_entries(path.read_bytes()) for name, path in files(base).items() if name.endswith(".ico")
    }
    return {"resvg": version, "png_rgba_sha256": png, "ico": ico}


def meta_text(meta: dict[str, object]) -> str:
    return json.dumps(meta, indent=2, sort_keys=True, ensure_ascii=False) + "\n"
