"""Scope a stylesheet under one root class, so it can sit inside another document without leaking.

Only the CSS this package writes goes through here (plain rules, `@media`, `@keyframes`), so the parser is small:
it splits blocks by brace depth and selector lists by top-level commas.
"""

import re

_ROOT_STATE = re.compile(r"^(:root(?:\[[^\]]*\]|:not\((?:\[[^\]]*\])\))*)\s*(.*)$", re.DOTALL)
_AT_NESTED = ("@media", "@supports")


def _split_top(text: str, sep: str) -> list[str]:
    parts: list[str] = []
    depth = 0
    start = 0
    for index, char in enumerate(text):
        if char in "([":
            depth += 1
        elif char in ")]":
            depth -= 1
        elif char == sep and depth == 0:
            parts.append(text[start:index])
            start = index + 1
    parts.append(text[start:])
    return parts


def _blocks(css: str) -> list[tuple[str, str]]:
    """Top-level `(prelude, body)` pairs of a stylesheet."""
    out: list[tuple[str, str]] = []
    depth = 0
    prelude_start = 0
    body_start = 0
    prelude = ""
    for index, char in enumerate(css):
        if char == "{":
            if depth == 0:
                prelude = css[prelude_start:index].strip()
                body_start = index + 1
            depth += 1
        elif char == "}":
            depth -= 1
            if depth == 0:
                out.append((prelude, css[body_start:index]))
                prelude_start = index + 1
    return out


def _selector(selector: str, root: str) -> str:
    sel = selector.strip()
    if not sel:
        return sel
    state = _ROOT_STATE.match(sel)
    if state:  # a host-state condition (theme attribute) in front of the brand root
        return f"{state.group(1)} {root} {state.group(2)}".rstrip()
    if sel in {"html", "body"}:
        return root
    if sel.startswith(("html ", "body ")):
        return f"{root} {sel.split(' ', 1)[1]}"
    return f"{root} {sel}"


def scope_css(css: str, root: str = ".bk-book") -> str:
    """Every selector of `css` is prefixed with `root`; at-rules keep their shape."""
    out: list[str] = []
    for prelude, body in _blocks(css):
        if prelude.startswith(_AT_NESTED):
            out.append(f"{prelude}{{{scope_css(body, root)}}}")
        elif prelude.startswith("@"):
            out.append(f"{prelude}{{{body}}}")
        else:
            selectors = ",".join(_selector(s, root) for s in _split_top(prelude, ","))
            out.append(f"{selectors}{{{body}}}")
    return "".join(out)


def strip_comments(css: str) -> str:
    return re.sub(r"/\*.*?\*/", "", css, flags=re.DOTALL)
