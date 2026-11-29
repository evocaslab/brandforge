"""One validator per registered export format: the contract test (`test_exporters.py`) fails for an exporter without one.

A validator takes what the exporter rendered (kit-relative path -> text) and returns the problems found; an empty list
means every file is valid for the spec version the exporter targets. Add the entry with the exporter.
"""

import json
from collections.abc import Callable

from brandforge.exporters import dtcg
from tests.dtcg import validate as validate_dtcg

type Validator = Callable[[dict[str, str]], list[str]]


def _dtcg(files: dict[str, str]) -> list[str]:
    return validate_dtcg(json.loads(files[dtcg.OUTPUT]))


VALIDATORS: dict[str, Validator] = {
    dtcg.NAME: _dtcg,
}
