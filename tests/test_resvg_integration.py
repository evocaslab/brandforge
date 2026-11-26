"""PNG and ICO export with a real resvg: the binary on PATH or the `brandkit:local` Docker image.

Skipped when neither exists (`just docker-build` creates the image). The container runs as the calling user, so the files it writes
stay removable.
"""

import os
import shutil
import struct
import subprocess
from pathlib import Path

import pytest
from typer.testing import CliRunner

from evocaslab_brandkit.build import find_resvg
from evocaslab_brandkit.cli import app

IMAGE = "brandkit:local"
PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"
EXPECTED = {
    "favicon-16.png": 16,
    "favicon-32.png": 32,
    "favicon-48.png": 48,
    "apple-touch-icon.png": 180,
    "icon-192.png": 192,
    "icon-512.png": 512,
    "icon-maskable-512.png": 512,
    "avatar-400.png": 400,
    "avatar-1024.png": 1024,
}


def _have_image() -> bool:
    docker = shutil.which("docker")
    if docker is None:
        return False
    done = subprocess.run([docker, "image", "inspect", IMAGE], capture_output=True, check=False, timeout=30)
    return done.returncode == 0


def _build(root: Path) -> None:
    if find_resvg() is not None:
        assert CliRunner().invoke(app, ["build", str(root)]).exit_code == 0
        return
    done = subprocess.run(
        [
            shutil.which("docker") or "docker",
            "run",
            "--rm",
            "--user",
            f"{os.getuid()}:{os.getgid()}",
            "-v",
            f"{root}:/work",
            "-w",
            "/work",
            IMAGE,
            "build",
            ".",
        ],
        capture_output=True,
        text=True,
        check=False,
        timeout=300,
    )
    assert done.returncode == 0, done.stderr


@pytest.mark.skipif(
    find_resvg() is None and not _have_image(),
    reason="neither resvg nor the brandkit:local image is available",
)
def test_build_writes_valid_pngs_and_ico(tmp_path: Path) -> None:
    assert CliRunner().invoke(app, ["init", str(tmp_path)]).exit_code == 0
    _build(tmp_path)
    png = tmp_path / "brand" / "generated" / "png"
    for name, size in EXPECTED.items():
        data = (png / name).read_bytes()
        assert data[:8] == PNG_SIGNATURE, name
        assert struct.unpack(">II", data[16:24]) == (size, size), name
    ico = (tmp_path / "brand" / "generated" / "favicon.ico").read_bytes()
    assert ico[:4] == b"\x00\x00\x01\x00"
    count = struct.unpack("<H", ico[4:6])[0]
    sizes = [ico[6 + 16 * i] for i in range(count)]
    assert sizes == [16, 32, 48]
    assert CliRunner().invoke(app, ["check", str(tmp_path), "--strict"]).exit_code == 0
