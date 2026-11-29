"""DTCG: `generated/tokens.json`, the W3C Design Tokens format. Always on; the document itself is `tokens.tokens_json`."""

from brandforge.config import GENERATED_DIR, Brand
from brandforge.tokens import tokens_json

NAME = "dtcg"
SPEC = "W3C Design Tokens Format Module (DTCG)"
SPEC_VERSION = "2025.10"
URL = "https://www.designtokens.org/tr/2025.10/format/"
NOTE = "Colour roles (light and dark), font families, self-hosted fonts and typed custom tokens."
OUTPUT = f"{GENERATED_DIR}/tokens.json"


def render(brand: Brand) -> dict[str, str]:
    return {OUTPUT: tokens_json(brand)}
