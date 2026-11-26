"""Text for the brand-book sections: a small Markdown subset and raw local HTML, both checked to load nothing."""

import re
from html import escape

_HTML_UNSAFE: tuple[tuple[str, str], ...] = (
    (r"<script\b", "<script> element"),
    (r"<(?:link|iframe|object|embed|base|meta)\b", "link, frame or embed element"),
    (r"""\b(?:src|srcset|poster|data)\s*=\s*["']?\s*(?:https?:)?//""", "external src"),
    (r"""\son\w+\s*=""", "inline event handler"),
    (r"url\(\s*[\"']?(?:https?:)?//", "external url()"),
    (r"@import\b", "CSS @import"),
    (r"""\bhref\s*=\s*["']?\s*javascript:""", "javascript: link"),
)
_MD_IMAGE = re.compile(r"!\[[^\]]*\]\(\s*<?(?:[a-z][a-z0-9+.-]*:)?//")
_LINK = re.compile(r"\[([^\]]+)\]\(([^)\s]+)\)")
_SAFE_URL = re.compile(r"^(?:https?://|mailto:|#|\.{0,2}/|[\w.-]+(?:/|$))", re.IGNORECASE)


def unsafe(text: str, suffix: str) -> list[str]:
    """Reasons a section file would load or run something; empty when it is safe to inline."""
    if suffix.lower() == ".md":
        return ["external image"] if _MD_IMAGE.search(text) else []
    return [reason for pattern, reason in _HTML_UNSAFE if re.search(pattern, text, re.IGNORECASE)]


def _inline(raw: str) -> str:
    text = escape(raw, quote=False)
    text = re.sub(r"`([^`]+)`", r"<code>\1</code>", text)
    text = re.sub(r"\*\*([^*]+)\*\*", r"<strong>\1</strong>", text)
    text = re.sub(r"(?<![*\w])\*([^*\n]+)\*(?![*\w])", r"<em>\1</em>", text)

    def link(match: re.Match[str]) -> str:
        url = match.group(2)
        if not _SAFE_URL.match(url):
            return match.group(1)
        return f'<a href="{escape(url, quote=True)}">{match.group(1)}</a>'

    return _LINK.sub(link, text)


def markdown(text: str) -> str:
    """Headings (# to ###, shown as h3 to h5), paragraphs, `-`/`1.` lists, bold, italic, code and links."""
    out: list[str] = []
    for block in re.split(r"\n\s*\n", text.strip()):
        lines = [line.rstrip() for line in block.splitlines() if line.strip()]
        if not lines:
            continue
        heading = re.match(r"^(#{1,3})\s+(.*)$", lines[0])
        if heading and len(lines) == 1:
            level = len(heading.group(1)) + 2
            out.append(f"<h{level}>{_inline(heading.group(2))}</h{level}>")
        elif all(re.match(r"^\s*[-*]\s+", line) for line in lines):
            items = "".join(f"<li>{_inline(re.sub(r'^\s*[-*]\s+', '', line))}</li>" for line in lines)
            out.append(f"<ul>{items}</ul>")
        elif all(re.match(r"^\s*\d+[.)]\s+", line) for line in lines):
            items = "".join(f"<li>{_inline(re.sub(r'^\s*\d+[.)]\s+', '', line))}</li>" for line in lines)
            out.append(f"<ol>{items}</ol>")
        else:
            out.append(f"<p>{_inline(' '.join(lines))}</p>")
    return "".join(out)


def render(text: str, suffix: str) -> str:
    """HTML for a section file: Markdown is converted, HTML is used as written (see `unsafe`)."""
    return text if suffix.lower() == ".html" else markdown(text)


def paragraphs(text: str) -> str:
    """Plain text from brand.yaml (blank line = new paragraph) as escaped `<p>` elements."""
    return "".join(f"<p>{escape(p.strip())}</p>" for p in re.split(r"\n\s*\n", text.strip()) if p.strip())
