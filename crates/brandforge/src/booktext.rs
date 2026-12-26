//! Text for the brand-book sections: a small Markdown subset and raw local HTML, both checked to load nothing.
//!
//! Port of `src/brandforge/booktext.py`; output is byte for byte the same (`tests/data/parity/book.json`).

use std::sync::LazyLock;

use regex::{Captures, Regex};

use crate::banner::html_escape;
use crate::text::{SPACE, WORD, py_space, strip};

/// Why a pattern would load or run something, with the reason shown to the user.
const HTML_UNSAFE: [(&str, &str); 7] = [
    (r"<script\b", "<script> element"),
    (
        r"<(?:link|iframe|object|embed|base|meta)\b",
        "link, frame or embed element",
    ),
    (
        r#"\b(?:src|srcset|poster|data)[SP]*=[SP]*["']?[SP]*(?:https?:)?//"#,
        "external src",
    ),
    (r"[SP]on[WORD]+[SP]*=", "inline event handler"),
    (r#"url\([SP]*["']?(?:https?:)?//"#, "external url()"),
    (r"@import\b", "CSS @import"),
    (
        r#"\bhref[SP]*=[SP]*["']?[SP]*javascript:"#,
        "javascript: link",
    ),
];

fn compile(pattern: &str, ignore_case: bool) -> Option<Regex> {
    let pattern = pattern.replace("[SP]", SPACE).replace("[WORD]", WORD);
    let pattern = if ignore_case {
        format!("(?i){pattern}")
    } else {
        pattern
    };
    Regex::new(&pattern).ok()
}

static UNSAFE_RULES: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    HTML_UNSAFE
        .iter()
        .filter_map(|(pattern, reason)| compile(pattern, true).map(|re| (re, *reason)))
        .collect()
});
static MD_IMAGE: LazyLock<Option<Regex>> =
    LazyLock::new(|| compile(r"!\[[^\]]*\]\([SP]*<?(?:[a-z][a-z0-9+.-]*:)?//", false));
static LINK: LazyLock<Option<Regex>> =
    LazyLock::new(|| compile(r"\[([^\]]+)\]\(([^)\s]+)\)", false));
static SAFE_URL: LazyLock<Option<Regex>> = LazyLock::new(|| {
    compile(
        r"^(?:https?://|mailto:|#|\.{0,2}/|[[WORD].-]+(?:/|$))",
        true,
    )
});
static CODE: LazyLock<Option<Regex>> = LazyLock::new(|| compile(r"`([^`]+)`", false));
static STRONG: LazyLock<Option<Regex>> = LazyLock::new(|| compile(r"\*\*([^*]+)\*\*", false));
static BLOCKS: LazyLock<Option<Regex>> = LazyLock::new(|| compile(r"\n[SP]*\n", false));
static HEADING: LazyLock<Option<Regex>> = LazyLock::new(|| compile(r"^(#{1,3})[SP]+(.*)$", false));
static BULLET: LazyLock<Option<Regex>> = LazyLock::new(|| compile(r"^[SP]*[-*][SP]+", false));
static NUMBER: LazyLock<Option<Regex>> = LazyLock::new(|| compile(r"^[SP]*\d+[.)][SP]+", false));

/// `html.escape(text, quote=False)`: `&`, `<` and `>` only.
fn escape_plain(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Reasons a section file would load or run something; empty when it is safe to inline.
#[must_use]
pub fn unsafe_reasons(text: &str, suffix: &str) -> Vec<&'static str> {
    if suffix.to_lowercase() == ".md" {
        let found = MD_IMAGE.as_ref().is_some_and(|re| re.is_match(text));
        return if found {
            vec!["external image"]
        } else {
            vec![]
        };
    }
    UNSAFE_RULES
        .iter()
        .filter(|(re, _)| re.is_match(text))
        .map(|(_, reason)| *reason)
        .collect()
}

fn replace_all(pattern: &LazyLock<Option<Regex>>, text: &str, with: &str) -> String {
    match pattern.as_ref() {
        Some(re) => re.replace_all(text, with).into_owned(),
        None => text.to_owned(),
    }
}

fn is_word(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

/// `(?<![*\w])\*([^*\n]+)\*(?![*\w])` replaced by `<em>\1</em>`: the regex crate has no look-around.
///
/// The body cannot hold `*`, so the closing star is the first one after the opening star; a start that fails is
/// skipped by one character, as the regex scan does.
fn emphasis(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < chars.len() {
        if chars[index] == '*'
            && (index == 0 || !(chars[index - 1] == '*' || is_word(chars[index - 1])))
        {
            let end = chars[index + 1..]
                .iter()
                .position(|&c| c == '*' || c == '\n')
                .map(|offset| index + 1 + offset);
            if let Some(end) = end
                && end > index + 1
                && chars[end] == '*'
                && chars
                    .get(end + 1)
                    .is_none_or(|&c| !(c == '*' || is_word(c)))
            {
                out.push_str("<em>");
                out.extend(&chars[index + 1..end]);
                out.push_str("</em>");
                index = end + 1;
                continue;
            }
        }
        out.push(chars[index]);
        index += 1;
    }
    out
}

fn link(captures: &Captures<'_>) -> String {
    let url = &captures[2];
    let safe = SAFE_URL.as_ref().is_some_and(|re| re.is_match(url));
    if safe {
        // `escape_plain` has already escaped `&`, `<` and `>`: only the quotes are left.
        let url = url.replace('"', "&quot;").replace('\'', "&#x27;");
        format!("<a href=\"{url}\">{}</a>", &captures[1])
    } else {
        captures[1].to_owned()
    }
}

fn inline(raw: &str) -> String {
    let text = escape_plain(raw);
    let text = replace_all(&CODE, &text, "<code>$1</code>");
    let text = replace_all(&STRONG, &text, "<strong>$1</strong>");
    let text = emphasis(&text);
    match LINK.as_ref() {
        Some(re) => re.replace_all(&text, link).into_owned(),
        None => text,
    }
}

/// `str.splitlines()`: also splits at `\r`, `\x0b`, `\x0c`, `\x1c` to `\x1e`, `\x85`, ` ` and ` `.
fn py_splitlines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((index, c)) = chars.next() {
        if !matches!(
            c,
            '\n' | '\r'
                | '\x0b'
                | '\x0c'
                | '\x1c'
                | '\x1d'
                | '\x1e'
                | '\u{85}'
                | '\u{2028}'
                | '\u{2029}'
        ) {
            continue;
        }
        lines.push(&text[start..index]);
        start = index + c.len_utf8();
        if c == '\r'
            && let Some(&(next, '\n')) = chars.peek()
        {
            start = next + 1;
            chars.next();
        }
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}

fn is_match(pattern: &LazyLock<Option<Regex>>, text: &str) -> bool {
    pattern.as_ref().is_some_and(|re| re.is_match(text))
}

/// `<tag>inner</tag>`.
fn element(tag: &str, inner: &str) -> String {
    format!("<{tag}>{inner}</{tag}>")
}

fn list(lines: &[&str], marker: &LazyLock<Option<Regex>>, tag: &str) -> String {
    let items: String = lines
        .iter()
        .map(|line| element("li", &inline(&replace_all(marker, line, ""))))
        .collect();
    element(tag, &items)
}

fn blocks(text: &str) -> Vec<&str> {
    match BLOCKS.as_ref() {
        Some(re) => re.split(text).collect(),
        None => vec![text],
    }
}

/// Headings (`#` to `###`, shown as h3 to h5), paragraphs, `-`/`1.` lists, bold, italic, code and links.
#[must_use]
pub fn markdown(text: &str) -> String {
    let mut out = String::new();
    for block in blocks(strip(text)) {
        let lines: Vec<&str> = py_splitlines(block)
            .into_iter()
            .filter(|line| !strip(line).is_empty())
            .map(|line| line.trim_end_matches(py_space))
            .collect();
        let Some(first) = lines.first() else {
            continue;
        };
        let heading = HEADING.as_ref().and_then(|re| re.captures(first));
        if let (Some(found), 1) = (heading, lines.len()) {
            let tag = format!("h{}", found[1].len() + 2);
            out.push_str(&element(&tag, &inline(&found[2])));
        } else if lines.iter().all(|line| is_match(&BULLET, line)) {
            out.push_str(&list(&lines, &BULLET, "ul"));
        } else if lines.iter().all(|line| is_match(&NUMBER, line)) {
            out.push_str(&list(&lines, &NUMBER, "ol"));
        } else {
            out.push_str(&element("p", &inline(&lines.join(" "))));
        }
    }
    out
}

/// HTML for a section file: Markdown is converted, HTML is used as written (see [`unsafe_reasons`]).
#[must_use]
pub fn render(text: &str, suffix: &str) -> String {
    if suffix.to_lowercase() == ".html" {
        text.to_owned()
    } else {
        markdown(text)
    }
}

/// Plain text from brand.yaml (blank line = new paragraph) as escaped `<p>` elements.
#[must_use]
pub fn paragraphs(text: &str) -> String {
    blocks(strip(text))
        .into_iter()
        .map(strip)
        .filter(|p| !p.is_empty())
        .map(|p| element("p", &html_escape(p)))
        .collect()
}
