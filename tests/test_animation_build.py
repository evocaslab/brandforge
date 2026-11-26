"""Animated build output of the sample kit: guarded CSS, loader, idempotence."""

from pathlib import Path

from typer.testing import CliRunner

from evocaslab_brandkit import animation
from evocaslab_brandkit.cli import app
from evocaslab_brandkit.config import Animation

runner = CliRunner()


def test_animated_svg_is_guarded_and_build_is_idempotent(tmp_path: Path) -> None:
    assert runner.invoke(app, ["init", str(tmp_path)]).exit_code == 0
    assert runner.invoke(app, ["build", str(tmp_path)]).exit_code == 0
    generated = tmp_path / "brand" / "generated"
    animated = (generated / "animated.svg").read_text(encoding="utf-8")
    assert "prefers-reduced-motion:no-preference" in animated.replace(" ", "")
    assert "@keyframes" in animated
    before = {p.name: p.read_bytes() for p in generated.rglob("*") if p.is_file()}
    assert "brandkit-animate.js" in before
    second = runner.invoke(app, ["build", str(tmp_path)])
    assert second.exit_code == 0
    assert before == {p.name: p.read_bytes() for p in generated.rglob("*") if p.is_file()}


def test_unknown_animation_target_is_an_error(tmp_path: Path) -> None:
    assert runner.invoke(app, ["init", str(tmp_path)]).exit_code == 0
    brand = tmp_path / "brand" / "brand.yaml"
    text = brand.read_text(encoding="utf-8")
    assert "#hub" in text
    brand.write_text(text.replace("#hub", "#nowhere", 1), encoding="utf-8")
    result = runner.invoke(app, ["check", str(tmp_path)])
    assert result.exit_code == 1
    assert "animation-invalid" in result.output


# --- draw-fill and the opacity-only reduce rule ---------------------------------------------------------------

_SHAPE = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10">'
    '<path id="m" d="M0 0L10 10" fill="#000"{extra}/></svg>'
)
_STROKE = ' stroke="#000" stroke-width="1" stroke-opacity="0"'


def _fill_animation() -> Animation:
    return Animation.model_validate({"duration": 2, "parts": [{"target": "#m", "preset": "draw-fill"}]})


def test_draw_fill_needs_a_stroke_to_draw() -> None:
    assert animation.problems(_SHAPE.format(extra=""), _fill_animation())
    assert animation.problems(_SHAPE.format(extra=_STROKE), _fill_animation()) == []


def test_draw_fill_draws_fills_then_removes_the_outline() -> None:
    out = animation.render(_SHAPE.format(extra=_STROKE), _fill_animation())
    assert 'pathLength="1"' in out
    assert out.count("@keyframes") == 3  # draw, fill, outline out
    assert not animation.unguarded_animation(out)


def test_reduce_block_that_only_fades_is_not_unguarded() -> None:
    fade = "@keyframes p{from{opacity:.4}to{opacity:1}}"
    guarded = f"@media (prefers-reduced-motion:no-preference){{#a{{animation:p 1s infinite}}}}{fade}"
    pulse = "@media (prefers-reduced-motion:reduce){#a{animation:p 2s infinite}}"
    assert not animation.unguarded_animation(guarded + pulse)
    move = (
        "@keyframes q{to{transform:rotate(9deg)}}"
        "@media (prefers-reduced-motion:reduce){#a{animation:q 2s infinite}}"
    )
    assert animation.unguarded_animation(move)
