"""`dev` command vectors for the Rust port: the CLI run step by step on the golden kit, bytes of brand.yaml after each.

Dates are always given with `--date` (the default is today). The Rust test replays the same steps on a copy of the
golden kit and compares exit code, both output streams and the whole brand.yaml.
"""

import json
import shutil
import tempfile
from dataclasses import asdict, dataclass
from pathlib import Path

from typer.testing import CliRunner

from brandforge.cli import app

GOLDEN = Path(__file__).parent / "golden" / "sample-kit"
KIT = "<KIT>"

# A hand-written block between two sections: flow style, an unquoted date, a comment line that belongs to the next key.
HAND_BLOCK = """\
# Explorations (kept as written, only the block below is rewritten).
development:
  items:
    - {id: tag, title: {uk: Тег, en: Tag}, kind: copy, status: idea, variants: [], comments: []}
    - id: mark
      title: {en: Mark, uk: Знак}
      kind: mark
      status: exploring
      variants:
        - {id: round, label: Round, author: Ana, date: 2026-11-20, path: dev/round.svg}
      comments:
        - {id: c1, author: Ana, date: 2026-11-21, text: First}
        - {id: c3, author: Bo, date: 2026-11-22, text: "Third: with a colon"}

"""
LONG_TITLE = (
    "A long title that runs well past the line width so the emitter has to fold it onto several lines "
    "when it writes the block back, with 'quotes' and words enough to wrap twice or more than that"
)


@dataclass(frozen=True)
class Step:
    args: list[str]
    exit_code: int
    stdout: str
    stderr: str
    brand: str


@dataclass(frozen=True)
class Scenario:
    name: str
    start: str
    steps: list[Step]


def _scenarios() -> dict[str, tuple[str, list[list[str]]]]:
    golden = (GOLDEN / "brand.yaml").read_text(encoding="utf-8")
    hand = golden.replace("# Who owns the marks", HAND_BLOCK + "# Who owns the marks", 1)
    d = "--date=2026-12-01"
    plain: list[list[str]] = [
        ["add-item", KIT, "wordmark", "--kind", "lockup", "--title", "Wordmark ideas"],
        ["add-item", KIT, "wordmark", "--kind", "lockup", "--title", "again"],
        ["add-item", KIT, "tone", "--kind", "copy", "--title", "Yes: it's #1 - ok", "--status", "candidate"],
        ["add-item", KIT, "long", "--kind", "name", "--title", LONG_TITLE],
        ["add-item", KIT, "odd", "--kind", "nope", "--title", "Bad kind"],
        [
            "add-variant",
            KIT,
            "wordmark",
            "bold",
            "--label",
            "Bold",
            "--author",
            "Ana",
            "--path",
            "dev/a.svg",
            d,
        ],
        [
            "add-variant",
            KIT,
            "wordmark",
            "slim",
            "--label",
            "Slim",
            "--author",
            "Bo",
            "--text",
            "Example",
            d,
            "--pick",
        ],
        [
            "add-variant",
            KIT,
            "wordmark",
            "tints",
            "--label",
            "Tints",
            "--author",
            "Cy",
            "--colours",
            " ink = #0F766E ,paper=#FFFFFF,ink=#B45309,, ",
            d,
        ],
        ["add-variant", KIT, "wordmark", "bold", "--label", "B", "--author", "A", "--text", "x", d],
        ["add-variant", KIT, "wordmark", "none", "--label", "N", "--author", "A", d],
        [
            "add-variant",
            KIT,
            "wordmark",
            "two",
            "--label",
            "N",
            "--author",
            "A",
            "--text",
            "x",
            "--path",
            "y",
            d,
        ],
        ["add-variant", KIT, "wordmark", "bad", "--label", "N", "--author", "A", "--colours", "ink", d],
        ["add-variant", KIT, "ghost", "v", "--label", "N", "--author", "A", "--text", "x", d],
        [
            "add-variant",
            KIT,
            "wordmark",
            "late",
            "--label",
            "L",
            "--author",
            "A",
            "--text",
            "x",
            "--date=12/01/2026",
        ],
        ["comment", KIT, "wordmark", "--author", "Ana", "--text", "Looks good", d],
        ["comment", KIT, "wordmark", "--author", "Bo", "--text", "Agree: yes", "--reply-to", "c1", d],
        ["comment", KIT, "wordmark", "--author", "Bo", "--text", "Lost", "--reply-to", "c9", d],
        ["comment", KIT, "ghost", "--author", "Bo", "--text", "Nobody home", d],
        ["set-status", KIT, "wordmark", "chosen"],
        ["set-status", KIT, "wordmark", "chosen", "--became", "animated"],
        ["set-status", KIT, "wordmark", "chosen", "--became", "no-such-asset"],
        ["set-status", KIT, "wordmark", "rejected"],
        ["set-status", KIT, "wordmark", "nonsense"],
        ["set-status", KIT, "ghost", "idea"],
        ["add-item", f"{KIT}/nowhere", "x", "--kind", "mark", "--title", "T"],
    ]
    hand_steps: list[list[str]] = [
        ["add-item", KIT, "logo", "--kind", "mark", "--title", "Logo"],
        ["comment", KIT, "mark", "--author", "Cy", "--text", "Fourth", d],
        ["add-variant", KIT, "tag", "t1", "--label", "T", "--author", "A", "--text", "Tag line", d],
        ["set-status", KIT, "mark", "candidate"],
        ["add-item", KIT, "mark", "--kind", "mark", "--title", "dup"],
    ]
    return {"plain": (golden, plain), "hand": (hand, hand_steps)}


def _run(name: str, start: str, commands: list[list[str]]) -> Scenario:
    runner = CliRunner()
    steps: list[Step] = []
    with tempfile.TemporaryDirectory() as temporary:
        kit = Path(temporary) / "kit"
        shutil.copytree(GOLDEN, kit)
        _ = (kit / "brand.yaml").write_text(start, encoding="utf-8")
        for command in commands:
            args = ["dev", *[a.replace(KIT, str(kit)) for a in command]]
            result = runner.invoke(app, args)
            steps.append(
                Step(
                    args=command,
                    exit_code=result.exit_code,
                    stdout=result.stdout.replace(str(kit), KIT),
                    stderr=result.stderr.replace(str(kit), KIT),
                    brand=(kit / "brand.yaml").read_text(encoding="utf-8"),
                )
            )
    return Scenario(name, start, steps)


def dev_vectors() -> str:
    """`dev.json`: every scenario, its starting brand.yaml and each step's outcome."""
    scenarios = [_run(name, start, commands) for name, (start, commands) in _scenarios().items()]
    return json.dumps([asdict(s) for s in scenarios], ensure_ascii=False, indent=1) + "\n"
