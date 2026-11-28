"""Rewrite `tests/golden/` from a fresh build of the sample kit (`just q-golden-refresh`). Needs resvg."""

import shutil
import sys
import tempfile
from pathlib import Path

from tests.golden_corpus import (
    GOLDEN,
    KIT_NAME,
    META,
    SCHEMA_2,
    build_sample,
    files,
    meta_text,
    migrated_sample,
    raster_meta,
    resvg_version,
)


def main() -> int:
    version = resvg_version()
    if version is None:
        sys.stderr.write("refresh_golden: resvg not found (PATH, ~/.cargo/bin or BRANDFORGE_RESVG)\n")
        return 2
    with tempfile.TemporaryDirectory(prefix="brandforge-golden-") as tmp:
        built = build_sample(Path(tmp))
        target = GOLDEN / KIT_NAME
        if target.exists():
            shutil.rmtree(target)
        for name, path in files(built).items():
            (target / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, target / name)
        META.write_text(meta_text(raster_meta(built, version)), encoding="utf-8")
        SCHEMA_2.write_text(migrated_sample(Path(tmp) / "schema-2"), encoding="utf-8")
    sys.stdout.write(f"golden corpus refreshed with {version}\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
