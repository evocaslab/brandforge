"""CLI vectors for the Rust port: `frames` sheets of the golden kit and the `agent-help` page."""

import shutil
import tempfile
from pathlib import Path

from typer.testing import CliRunner

from brandforge.cli import app

GOLDEN = Path(__file__).parent / "golden" / "sample-kit"
COUNTS = (12, 2, 5)


def _invoke(*args: str) -> str:
    result = CliRunner().invoke(app, list(args))
    if result.exit_code != 0:
        raise RuntimeError(result.output)
    return result.output


REGISTRY_WORK = """\
repos:
  - url: https://github.com/o/golden.git
    tags: [library]
  - url: git@github.com:o/full
    tags: []
  - url: https://github.com/o/bad
  - url: https://github.com/o/plain
  - url: https://github.com/o/empty/
    tags: [cli, 3, true]
  - url: https://github.com/o/missing
    tags: [vue]
  - url: not a url
"""
REGISTRY_PERSONAL = """\
repos:
  - url: https://github.com/p/site
    tags: [docs]
"""
BAD_BRAND = "- a list\n"


def report_tree(root: Path) -> None:
    """The synthetic registry and clones `report` is run on (the Rust test builds the same tree)."""
    shared = root / "reg" / "shared"
    shared.mkdir(parents=True)
    (shared / "work.yaml").write_text(REGISTRY_WORK, encoding="utf-8")
    (shared / "personal.yaml").write_text(REGISTRY_PERSONAL, encoding="utf-8")
    repos = root / "repos"
    shutil.copytree(GOLDEN / "masters", repos / "o" / "golden" / "masters")
    for name in ("book", "fonts", "legal"):
        shutil.copytree(GOLDEN / name, repos / "o" / "golden" / name)
    shutil.copy(GOLDEN / "brand.yaml", repos / "o" / "golden" / "brand.yaml")
    shutil.copytree(GOLDEN, repos / "o" / "full" / "brand")
    (repos / "o" / "bad" / "brand").mkdir(parents=True)
    (repos / "o" / "bad" / "brand" / "brand.yaml").write_text(BAD_BRAND, encoding="utf-8")
    (repos / "o" / "plain" / "web").mkdir(parents=True)
    (repos / "o" / "plain" / "web" / "package.json").write_text("{}", encoding="utf-8")
    (repos / "o" / "empty").mkdir(parents=True)
    (repos / "p" / "site").mkdir(parents=True)


def report_vectors() -> dict[str, str]:
    """`report` on the synthetic tree, text and JSON; the temp root is written as `<ROOT>`."""
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        report_tree(root)
        args = ("report", str(root / "reg"), "--repos-root", str(root / "repos"))
        return {
            "report.txt": _invoke(*args).replace(str(root), "<ROOT>"),
            "report.json": _invoke(*args, "--json").replace(str(root), "<ROOT>"),
            "report-work.yaml": REGISTRY_WORK,
            "report-personal.yaml": REGISTRY_PERSONAL,
        }


def cli_vectors() -> dict[str, str]:
    """File name -> text: the agent-help page and, per `--count`, the frame sheets of the golden kit."""
    files: dict[str, str] = {"agent-help.txt": _invoke("agent-help"), **report_vectors()}
    with tempfile.TemporaryDirectory() as tmp:
        kit = Path(tmp) / "kit"
        kit.mkdir()
        for name in ("book", "fonts", "legal", "masters"):
            shutil.copytree(GOLDEN / name, kit / name)
        shutil.copy(GOLDEN / "brand.yaml", kit / "brand.yaml")
        for count in COUNTS:
            out = Path(tmp) / f"out{count}"
            first = _invoke("frames", str(kit), "--out", str(out), "--count", str(count))
            second = _invoke("frames", str(kit), "--out", str(out), "--count", str(count))
            summary = first.strip().splitlines()[-1]
            files[f"frames-{count}.txt"] = summary + "\n" + second.strip().splitlines()[-1] + "\n"
            for sheet in sorted(out.glob("*.html")):
                files[f"frames-{count}-{sheet.name}"] = sheet.read_text(encoding="utf-8")
    return files
