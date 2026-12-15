"""Vectors for `build` and `extension`: the file map the Python plan makes, for the Rust port to match byte for byte.

Brands are those of `tests/banner_cases.py` (the golden sample kit with small edits, and the repo's own kit, which has
a lockup and dark masters). A vector holds, for each text file the plan writes, its size and SHA-256; for each PNG the
plan renders, its size and the SHA-256 of its SVG source (the pixels are compared with `tests/golden/` instead, see
`crates/brandforge/tests/parity_build.rs`); and the ICO files with the PNGs they embed. The files are split so that none
passes the large-file hook (500 KB).
"""

import hashlib
import json
from dataclasses import asdict

from brandforge import build, config, extension
from tests.banner_cases import BRANDS, KITS, brand_of


def _sha(text: str) -> str:
    return hashlib.sha256(text.encode()).hexdigest()


def _plan_vector(brand_id: str) -> dict[str, object]:
    kit, brand = brand_of(BRANDS[brand_id])
    for hook in config.AFTER_LOAD:  # what `load_brand` does after parsing: marks the outlined lockups
        hook(kit, brand)
    toolbar = [asdict(row) for row in extension.toolbar_rows(kit, brand)]
    try:
        plan = build.plan(kit, brand)
    except build.BuildError as exc:
        return {"brand": brand_id, "error": str(exc), "toolbar": toolbar}
    return {
        "brand": brand_id,
        "texts": [[path, len(text.encode()), _sha(text)] for path, text in plan.texts.items()],
        "rasters": [[job.path, job.width, job.height, _sha(job.svg)] for job in plan.rasters],
        "ico": [[path, list(parts)] for path, parts in plan.ico.items()],
        "toolbar": toolbar,
        "fragment": extension.fragment(brand),
    }


def _dump(document: dict[str, object]) -> str:
    """One line per vector: a brand's file map is long, and indentation would triple its size."""
    lines = [json.dumps(vector, ensure_ascii=False, separators=(",", ":")) for vector in document["builds"]]  # type: ignore[attr-defined]
    head = json.dumps(
        {
            "kits": KITS,
            "brands": {
                name: {"kit": kit, "edits": [list(edit) for edit in edits]}
                for name, (kit, edits) in BRANDS.items()
            },
        },
        indent=1,
        ensure_ascii=False,
    )
    body = ",\n".join(f"  {line}" for line in lines)
    return f'{head[:-2]},\n "builds": [\n{body}\n ]\n}}\n'


def build_vectors() -> dict[str, str]:
    """File name under tests/data/parity/ -> text."""
    vectors = [_plan_vector(brand_id) for brand_id in BRANDS]
    third = -(-len(vectors) // 3)
    return {
        f"build-{part}.json": _dump({"builds": vectors[index * third : (index + 1) * third]})
        for index, part in enumerate("abc")
    }
