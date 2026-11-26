"""Generate the schema files from the models: `uv run python -m evocaslab_brandkit.schema_gen` rewrites the committed files.

`brand.schema.json` is the schema-1 shape (`Brand`), `brand.schema-2.json` the grouped schema-2 shape (`Brand2`, pre-release).
"""

import json
from pathlib import Path

from pydantic import BaseModel

from .config import Brand
from .config2 import Brand2
from .schema import SCHEMA_FILES

SCHEMA_DIALECT = "https://json-schema.org/draft/2020-12/schema"
SCHEMA_ID = "https://github.com/evocaslab/brandkit/raw/main/src/evocaslab_brandkit/brand.schema.json"
SCHEMA_ID_2 = "https://github.com/evocaslab/brandkit/raw/main/src/evocaslab_brandkit/brand.schema-2.json"
MODELS: dict[int, tuple[type[BaseModel], str, str]] = {
    1: (Brand, SCHEMA_ID, "brand.yaml"),
    2: (Brand2, SCHEMA_ID_2, "brand.yaml (schema 2, pre-release)"),
}


def generate_schema(version: int = 1) -> dict[str, object]:
    """Build the schema from the model: pinned dialect and id, and the `on` alias of `Rule.background`."""
    model, schema_id, title = MODELS[version]
    generated = model.model_json_schema(by_alias=True, mode="validation")
    rule = generated["$defs"]["Rule"]["properties"]
    rule["on"] = rule["background"] | {"title": "On", "description": "Alias of `background`."}
    return {"$schema": SCHEMA_DIALECT, "$id": schema_id, **generated, "title": title}


def render_schema(version: int = 1) -> str:
    """The committed file's exact text."""
    return json.dumps(generate_schema(version), indent=2, ensure_ascii=False) + "\n"


def main() -> None:
    for version, name in SCHEMA_FILES.items():
        target = Path(__file__).parent / name
        text = render_schema(version)
        if not target.exists() or target.read_text(encoding="utf-8") != text:
            target.write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
