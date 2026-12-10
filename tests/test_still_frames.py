"""The chosen `still` frame and the `frames` sheets."""

import base64
import re
import shutil
import subprocess
from collections.abc import Mapping
from pathlib import Path

import pytest
import yaml
from pydantic import ValidationError
from typer.testing import CliRunner

from brandforge import animation, still, svgtools
from brandforge.build import find_resvg
from brandforge.cli import app
from brandforge.config import Animation
from brandforge.sheet import frame_times

runner = CliRunner()
EXAMPLES = Path(__file__).parent.parent / "examples" / "motion"
MASTER = (EXAMPLES / "master.svg").read_text(encoding="utf-8")
ASSETS: list[dict[str, object]] = yaml.safe_load((EXAMPLES / "assets.yaml").read_text(encoding="utf-8"))
PASSED = next(a["animation"] for a in ASSETS if a["id"] == "progress-passed")


def _anim(*parts: Mapping[str, object], **extra: object) -> Animation:
    return Animation.model_validate({"duration": 2, "parts": list(parts), **extra})


def _still(declared: Animation) -> str:
    return animation.still_css(declared, MASTER)


def test_no_still_means_no_static_rules() -> None:
    declared = Animation.model_validate(PASSED)
    assert _still(declared) == ""
    assert re.sub(r"<style>.*</style>", "", animation.render(MASTER, declared)) == MASTER


def test_a_time_shows_the_check_and_hides_the_parts() -> None:
    declared = Animation.model_validate(PASSED).model_copy(update={"still": 2.9})
    rules = _still(declared)
    assert "#check{opacity:1}" in rules
    assert "#part0{opacity:0;fill:#FFFFFF}" in rules
    out = animation.render(MASTER, declared)
    assert out.index(rules) < out.index("@media")
    assert not animation.unguarded_animation(out)
    svgtools.parse(out)


def test_end_is_the_last_keyframe_and_zero_the_first() -> None:
    part = {"target": "#check", "preset": "fade"}
    assert _still(_anim(part, still="end")) == "#check{opacity:1}"
    assert _still(_anim(part, still=0)) == "#check{opacity:0}"
    assert _still(_anim(part, still="end", loop=True)) == "#check{opacity:1}"


def test_a_time_between_keyframes_blends_numbers_and_colours() -> None:
    assert _still(_anim({"target": "#check", "preset": "fade", "ease": "linear"}, still=0.5)) == (
        "#check{opacity:0.25}"
    )
    colour = {"target": "#part0", "preset": "colour", "from_colour": "#000000", "ease": "linear"}
    assert _still(_anim(colour, still=1)) == "#part0{fill:#808080}"


@pytest.mark.parametrize(
    ("part", "expected"),
    [
        ({"preset": "draw-in", "target": "#check"}, "stroke-dasharray:1;stroke-dashoffset:0"),
        ({"preset": "settle-rotate", "target": "#part0"}, "transform:rotate(0deg)"),
        ({"preset": "pulse", "target": "#part0"}, "transform:scale(1)"),
        ({"preset": "spin", "target": "#part0", "speed": 1}, "transform:rotate(720deg)"),
        ({"preset": "spin", "target": "#part0", "speed": 1, "end": "idle"}, "transform:rotate(360deg)"),
    ],
)
def test_every_preset_has_an_end_state(part: dict[str, object], expected: str) -> None:
    assert expected in _still(_anim(part, still="end"))


def test_easing_runs_from_zero_to_one() -> None:
    css = "@keyframes a{from{opacity:0}to{opacity:1}}#x{animation:a 1s EASE 0s both}"
    for ease in ("linear", "ease", "ease-in", "ease-out", "ease-in-out", "cubic-bezier(.2,.8,.2,1)"):
        sheet = css.replace("EASE", ease)
        assert still.static_rules(sheet, 0) == "#x{opacity:0}"
        assert still.static_rules(sheet, 1) == "#x{opacity:1}"
    assert still.static_rules(css.replace("EASE", "steps(4, end)"), 0.6) == "#x{opacity:0.5}"
    assert still.static_rules(css.replace("EASE", "step-end"), 0.6) == "#x{opacity:0}"


def test_easing_ignores_case_and_survives_zero_steps() -> None:
    css = "@keyframes a{from{opacity:0}to{opacity:1}}#x{animation:a 1s EASE 0s both}"
    assert "0s both paused" not in still.freeze(css.replace("EASE", "Ease-In"), 0.5)
    assert "Ease-In -0.5s both paused" in still.freeze(css.replace("EASE", "Ease-In"), 0.5)
    assert still.static_rules(css.replace("EASE", "STEPS(4, End)"), 0.6) == "#x{opacity:0.5}"
    assert still.static_rules(css.replace("EASE", "steps(0)"), 0.5) == "#x{opacity:0.5}"


def test_frame_sheets_show_the_lockup_text_as_paths(tmp_path: Path) -> None:
    assert runner.invoke(app, ["init", str(tmp_path)]).exit_code == 0
    kit = tmp_path / "brand"
    (kit / "masters" / "lockup.svg").write_text(
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 64">'
        '<text id="name" x="8" y="40" font-size="24">Example Co</text></svg>',
        encoding="utf-8",
    )
    entry = (
        "assets:\n  - {id: wordmark, form: lockup, path: masters/lockup.svg, "
        "animation: {duration: 1, parts: [{target: '#name', preset: fade}]}}\n"
    )
    brand = kit / "brand.yaml"
    brand.write_text(brand.read_text(encoding="utf-8").replace("assets:\n", entry, 1), encoding="utf-8")
    out = tmp_path / "sheets"
    result = runner.invoke(app, ["frames", str(tmp_path), "--out", str(out), "--count", "2"])
    assert result.exit_code == 0, result.output
    page = (out / "wordmark.html").read_text(encoding="utf-8")
    for data in re.findall(r"base64,([^\"]+)", page):
        frame = base64.b64decode(data).decode()
        assert "<text" not in frame
        assert 'id="name"' in frame


def test_still_past_the_duration_is_refused() -> None:
    with pytest.raises(ValidationError, match="over the total"):
        _anim({"target": "#check", "preset": "fade"}, still=3)


def test_resvg_draws_the_still(tmp_path: Path) -> None:
    resvg = find_resvg()
    if resvg is None:
        pytest.skip("resvg is not installed")

    def png(svg: str, name: str) -> bytes:
        source = tmp_path / f"{name}.svg"
        source.write_text(svg, encoding="utf-8")
        target = tmp_path / f"{name}.png"
        subprocess.run([resvg, str(source), str(target)], check=True)
        return target.read_bytes()

    declared = _anim({"target": "#check", "preset": "fade"}, still="end")
    shown = MASTER.replace('id="check" opacity="0"', 'id="check" opacity="1"')
    assert png(animation.render(MASTER, declared), "still") == png(shown, "shown")


def test_frame_times_are_even() -> None:
    part = {"target": "#check", "preset": "fade"}
    assert frame_times(_anim(part), 5) == [0, 0.5, 1, 1.5, 2]
    assert frame_times(_anim(part, loop=True), 4) == [0, 0.5, 1, 1.5]


def test_frames_command_writes_one_sheet_per_animation(tmp_path: Path) -> None:
    assert runner.invoke(app, ["init", str(tmp_path)]).exit_code == 0
    kit = tmp_path / "brand"
    shutil.copyfile(EXAMPLES / "master.svg", kit / "masters" / "motion.svg")
    brand = kit / "brand.yaml"
    block = "".join(f"  - {yaml.safe_dump(a, default_flow_style=True, width=10000)}" for a in ASSETS)
    brand.write_text(
        brand.read_text(encoding="utf-8").replace("assets:\n", f"assets:\n{block}", 1), encoding="utf-8"
    )
    out = tmp_path / "sheets"
    args = ["frames", str(tmp_path), "--out", str(out), "--count", "4"]
    first = runner.invoke(app, args)
    assert first.exit_code == 0, first.output
    names = {p.stem for p in out.iterdir()}
    assert names == {str(a["id"]) for a in ASSETS} | {"animated"}  # `animated` comes from the `init` sample
    page = (out / "opening.html").read_text(encoding="utf-8")
    frames = [base64.b64decode(data).decode() for data in re.findall(r"base64,([^\"]+)", page)]
    assert len(frames) == 5  # four times and the still
    assert frames[-1] == MASTER
    assert "2.8s linear -2.8s both paused" in frames[3]  # the last frame, paused at the end
    assert all("paused" in frame and "@media" not in frame for frame in frames[:-1])
    for frame in frames:
        svgtools.parse(frame)
    assert "<script" not in page
    assert "0 written, 6 unchanged" in runner.invoke(app, args).output
