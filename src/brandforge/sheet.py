"""`brandforge frames`: one self-contained page per animation with frames at even times, to review motion.

Each frame is the animated SVG with its animations paused at that time, shown as its own `<img>` (so ids and CSS of one
frame cannot touch another). The page has no script and loads nothing.
"""

import base64
import html
from pathlib import Path

from . import animation, lockup, still
from .build import read_master
from .config import Animation, Brand
from .timeline import num

_PAGE_CSS = (
    "body{font:14px system-ui,sans-serif;margin:24px;background:#f4f4f5;color:#18181b}"
    "main{display:flex;flex-wrap:wrap;gap:12px}figure{margin:0;text-align:center}"
    "img{display:block;width:160px;height:160px;background:#fff;border:1px solid #d4d4d8}"
)


def frame_times(declared: Animation, count: int) -> list[float]:
    """`count` even times over the duration; a loop leaves out its end, which is its start again."""
    steps = count if declared.loop else count - 1
    return [declared.duration * index / steps for index in range(count)]


def frame_svg(master: str, declared: Animation, time: float) -> str:
    """A still SVG document that shows the animation at `time`."""
    rules = still.freeze(animation.motion_css(declared, master), time)
    return animation.with_style(animation.prepare(master, declared), rules)


def _figure(svg: str, caption: str) -> str:
    data = base64.b64encode(svg.encode()).decode("ascii")
    return (
        f'<figure><img src="data:image/svg+xml;base64,{data}" alt="{caption}">'
        f"<figcaption>{caption}</figcaption></figure>"
    )


def page(asset_id: str, master: str, declared: Animation, count: int) -> str:
    """The frame sheet of one animation: the frames, then the still frame."""
    name = html.escape(asset_id)
    frames = [
        _figure(frame_svg(master, declared, time), f"{num(round(time, 3))} s")
        for time in frame_times(declared, count)
    ]
    rules = animation.still_css(declared, master)
    shown = animation.with_style(animation.prepare(master, declared), rules) if rules else master
    frames.append(_figure(shown, "still"))
    loop = ", loops" if declared.loop else ""
    return (
        '<!doctype html>\n<html lang="en"><head><meta charset="utf-8">'
        f"<title>{name}: frames</title><style>{_PAGE_CSS}</style></head>\n"
        f"<body><h1>{name}</h1><p>{num(declared.duration)} s{loop}</p>\n"
        f"<main>\n{chr(10).join(frames)}\n</main></body></html>\n"
    )


def write_sheets(kit: Path, brand: Brand, out: Path, count: int) -> tuple[list[Path], list[Path]]:
    """Write `<out>/<asset id>.html` per declared animation; (written, unchanged)."""
    written: list[Path] = []
    unchanged: list[Path] = []
    for asset in brand.assets:
        if asset.animation is None:
            continue
        master = lockup.drawn(kit, brand, asset, read_master(kit, asset.path))  # the text paths `build` ships
        data = page(asset.id, master, asset.animation, count).encode()
        target = out / f"{asset.id}.html"
        if target.is_file() and target.read_bytes() == data:
            unchanged.append(target)
            continue
        out.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
        written.append(target)
    return written, unchanged
