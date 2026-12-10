"""brandforge: check and build the brand files of an app from brand.yaml and its master SVGs."""

from . import config2 as config2  # registers the schema-2 reader with `config.parse_brand`
from . import exporters as exporters  # registers the export format names with `config.Brand`
from . import lockup as lockup  # registers the outlined lockups with `config.load_brand`

__version__ = "0.2.0"
