"""The shared timeline presets (`fade-out`, `slide`, `colour`, `back`, `loop`) and the examples in examples/motion."""

import re
import shutil
from pathlib import Path

import pytest
import yaml
from pydantic import ValidationError
from typer.testing import CliRunner

from brandforge import animation, svgtools
from brandforge.cli import app
from brandforge.config import Animation

runner = CliRunner()
EXAMPLES = Path(__file__).parent.parent / "examples" / "motion"
MASTER = (EXAMPLES / "master.svg").read_text(encoding="utf-8")
ASSETS: list[dict[str, object]] = yaml.safe_load((EXAMPLES / "assets.yaml").read_text(encoding="utf-8"))


def _anim(*parts: dict[str, object], **extra: object) -> Animation:
    return Animation.model_validate({"duration": 2, "parts": list(parts), **extra})


@pytest.mark.parametrize("asset", ASSETS, ids=[str(a["id"]) for a in ASSETS])
def test_example_is_valid_and_guarded(asset: dict[str, object]) -> None:
    declared = Animation.model_validate(asset["animation"])
    assert animation.problems(MASTER, declared) == []
    out = animation.render(MASTER, declared)
    assert out == animation.render(MASTER, declared)
    assert not animation.unguarded_animation(out)
    svgtools.parse(out)
    # One `animation:` list per target, or a later rule would drop an earlier one.
    rules = re.findall(r"(#\w+)\{animation:", out)
    assert len(rules) == len(set(rules))
    assert ("infinite" in out) == declared.loop
    # Without motion the file is the master itself.
    assert re.sub(r"<style>.*</style>", "", out) == MASTER


def test_example_kit_builds_and_checks(tmp_path: Path) -> None:
    assert runner.invoke(app, ["init", str(tmp_path)]).exit_code == 0
    kit = tmp_path / "brand"
    shutil.copyfile(EXAMPLES / "master.svg", kit / "masters" / "motion.svg")
    brand = kit / "brand.yaml"
    text = brand.read_text(encoding="utf-8")
    block = "".join(f"  - {yaml.safe_dump(a, default_flow_style=True, width=10000)}" for a in ASSETS)
    brand.write_text(text.replace("assets:\n", f"assets:\n{block}", 1), encoding="utf-8")
    assert runner.invoke(app, ["build", str(tmp_path)]).exit_code == 0
    checked = runner.invoke(app, ["check", str(tmp_path)])
    assert checked.exit_code == 0, checked.output
    assert "animation-invalid" not in checked.output
    dark = (kit / "generated" / "progress-passed-dark.svg").read_text(encoding="utf-8")
    assert "@keyframes" in dark


def test_hold_jump_and_back_keyframes() -> None:
    out = animation.render(
        MASTER,
        _anim(
            {"target": "#part0", "preset": "fade", "opacity": 0.5, "duration": 0.5, "back": True},
            {"target": "#part0", "preset": "fade-out", "start": 1, "duration": 0.5},
        ),
    )
    body = re.search(r"@keyframes bk0o\{(.*?\})\}", out)
    assert body is not None
    assert body.group(1) == (
        "0%{opacity:0.5;animation-timing-function:ease-out}"
        "12.5%{opacity:1;animation-timing-function:ease-out}"
        "25%{opacity:0.5;animation-timing-function:step-end}"
        "50%{opacity:1;animation-timing-function:ease-in}"
        "75%{opacity:0}100%{opacity:0}"
    )


def test_adjacent_parts_with_different_values_jump() -> None:
    out = animation.render(
        MASTER,
        _anim(
            {"target": "#part0", "preset": "fade-out", "duration": 1},
            {"target": "#part0", "preset": "fade-out", "start": 1},
        ),
    )
    assert "49.99%{opacity:0;animation-timing-function:step-end}50%{opacity:1" in out


def test_colour_takes_the_own_paint_and_a_legacy_preset_shares_the_list() -> None:
    out = animation.render(
        MASTER,
        _anim(
            {"target": "#check", "preset": "draw-in", "duration": 1},
            {"target": "#check", "preset": "colour", "from_colour": "#abcdef"},
            replay=["hover"],
        ),
    )
    assert "stroke:#ABCDEF" in out
    assert "stroke:#FFFFFF" in out
    assert "#check{animation:bk0 1s ease-out 0s both,bk0p 2s linear both}" in out
    assert "svg:hover #check{animation:bk0r " in out


def test_older_presets_keep_their_output() -> None:
    plain = _anim({"target": "#part0", "preset": "fade"})
    assert not plain.uses_timeline
    assert "#part0{animation:bk0 2s ease-out 0s both}" in animation.render(MASTER, plain)


@pytest.mark.parametrize(
    ("parts", "extra"),
    [
        ([{"target": "#a", "preset": "slide"}], {}),
        ([{"target": "#a", "preset": "colour"}], {}),
        ([{"target": "#a", "preset": "draw-in"}], {"loop": True}),
        ([{"target": "#a", "preset": "fade"}], {"loop": True, "replay": ["hover"]}),
        ([{"target": "#a", "preset": "fade"}, {"target": "#a", "preset": "fade-out", "start": 1}], {}),
    ],
)
def test_bad_declarations_are_refused(parts: list[dict[str, object]], extra: dict[str, object]) -> None:
    with pytest.raises(ValidationError):
        _anim(*parts, **extra)


def test_colour_without_paint_and_two_selectors_on_one_element_are_reported() -> None:
    master = '<svg viewBox="0 0 4 4"><g id="g" class="c"><path d="M0 0h4"/></g></svg>'
    found = animation.problems(
        master,
        _anim(
            {"target": "#g", "preset": "colour", "from_colour": "#000000"},
            {"target": ".c", "preset": "fade-out"},
        ),
    )
    assert any("hex `fill` or `stroke`" in m for m in found)
    assert any("same element" in m for m in found)
