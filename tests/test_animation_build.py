"""Animated build output of the sample kit: guarded CSS, loader, idempotence."""

from pathlib import Path

from typer.testing import CliRunner

from brandkit.cli import app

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
