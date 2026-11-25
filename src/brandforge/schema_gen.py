"""Generate `brand.schema.json` from the model: `uv run python -m brandforge.schema_gen` rewrites the committed file."""

import json
from pathlib import Path

from .config import Brand
from .schema import SCHEMA_FILE

SCHEMA_DIALECT = "https://json-schema.org/draft/2020-12/schema"
SCHEMA_ID = "https://github.com/evocaslab/brandforge/raw/main/src/brandforge/brand.schema.json"


def generate_schema() -> dict[str, object]:
    """Build the schema from the model: pinned dialect and id, and the `on` alias of `Rule.background`."""
    generated = Brand.model_json_schema(by_alias=True, mode="validation")
    rule = generated["$defs"]["Rule"]["properties"]
    rule["on"] = rule["background"] | {"title": "On", "description": "Alias of `background`."}
    return {"$schema": SCHEMA_DIALECT, "$id": SCHEMA_ID, **generated, "title": "brand.yaml"}


def render_schema() -> str:
    """The committed file's exact text."""
    return json.dumps(generate_schema(), indent=2, ensure_ascii=False) + "\n"


def main() -> None:
    target = Path(__file__).parent / SCHEMA_FILE
    text = render_schema()
    if not target.exists() or target.read_text(encoding="utf-8") != text:
        target.write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
