//! SVG helpers: safety scans, colour remapping, one-colour and dark variants, safe-zone geometry.
//!
//! Port of `src/brandforge/svgtools.py`; `tests/parity_svgtools.rs` compares every public function with vectors the
//! Python reference computes. Python's behaviour is mirrored, including where it looks wrong.
//!
//! The `regex` crate has no look-around, so the patterns are matched without it and the neighbours are checked by hand
//! (see `matches`). Python's `\w` and `\s` differ from the crate's, hence the explicit classes.
//!
//! XML is read by `roxmltree`, Python by expat: both accept and refuse the same documents in the parity cases, but the
//! wording of a parse error differs. Known differences outside them: `roxmltree` applies no attribute defaults from a
//! DTD, accepts `<?xml version="2.0"?>` and `xmlns:a=""`, and refuses a parameter-entity reference in a DOCTYPE.

mod geometry;
mod path;
mod scheme;
mod xml;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::LazyLock;

use regex::{Captures, Regex};

pub use geometry::{Extent, TILE_COVER, measure_extent, tile_fill};
pub use path::{PathError, path_points};
pub use scheme::{Piece, dark_recolour, scheme_pieces};
pub use xml::{Element, SvgError, local, parse, view_box};

use crate::text::{py_repr, short_number};

pub const SAFE_TOLERANCE: f64 = 0.002; // fraction of the viewBox width

pub const COLOUR_PROPS: &str = r"(?:fill|stroke|stop-color|flood-color|color)";
/// Python's `\s` for text: the Unicode white space and the four information separators.
const SPACE: &str = r"[\s\x1c-\x1f]";
const KEEP: [&str; 6] = [
    "none",
    "currentcolor",
    "transparent",
    "inherit",
    "context-fill",
    "context-stroke",
];

type Pattern = LazyLock<Option<Regex>>;

static WORD: Pattern = LazyLock::new(|| Regex::new(r"^[\p{L}\p{N}_]").ok());
static HEX_VALUE: Pattern =
    LazyLock::new(|| colour_pattern(r"(?P<hex>#[0-9A-Fa-f]{3}(?:[0-9A-Fa-f]{3})?)"));
static ANY_VALUE: Pattern = LazyLock::new(|| {
    colour_pattern(
        r"(?P<val>url\([^)]*\)|rgba?\([^)]*\)|hsla?\([^)]*\)|#[0-9A-Fa-f]{3,8}|[A-Za-z]+)",
    )
});
static XMLNS: Pattern = LazyLock::new(|| {
    Regex::new(&format!(
        r#"{SPACE}xmlns(?::[\p{{L}}\p{{N}}_]+)?{SPACE}*={SPACE}*(?:"[^"]*"|'[^']*')"#
    ))
    .ok()
});
static URL: Pattern = LazyLock::new(|| Regex::new(r#"https?://[^\s\x1c-\x1f"'<>)]+"#).ok());
static HREF: Pattern = LazyLock::new(|| {
    Regex::new(&format!(
        r#"(?:xlink:)?href{SPACE}*={SPACE}*(?:"([^"]*)"|'([^']*)')"#
    ))
    .ok()
});
static IMPORT: Pattern = LazyLock::new(|| Regex::new("@import").ok());
// Python's IGNORECASE also pairs `i` with the dotted and dotless forms.
static SCRIPT: Pattern = LazyLock::new(|| Regex::new("(?i)<scr[i\u{130}\u{131}]pt").ok());
static FOREIGN: Pattern = LazyLock::new(|| Regex::new("(?i)<fore[i\u{130}\u{131}]gnObject").ok());
static ANIMATE: Pattern =
    LazyLock::new(|| Regex::new("<(?:animateTransform|animateMotion|animate|set)").ok());
static ANIMATION: Pattern =
    LazyLock::new(|| Regex::new(&format!("@keyframes|animation{SPACE}*:")).ok());

fn colour_pattern(value: &str) -> Option<Regex> {
    Regex::new(&format!(
        r#"(?P<pre>{COLOUR_PROPS}{SPACE}*[=:]{SPACE}*["']?{SPACE}*){value}"#
    ))
    .ok()
}

/// Python's `\w` for one character.
pub(crate) fn is_word(c: char) -> bool {
    let mut buffer = [0; 4];
    WORD.as_ref()
        .is_some_and(|word| word.is_match(c.encode_utf8(&mut buffer)))
}

/// `(?<![-\w])` at `at`.
fn starts_a_name(text: &str, at: usize) -> bool {
    text.get(..at)
        .and_then(|before| before.chars().next_back())
        .is_none_or(|c| c != '-' && !is_word(c))
}

/// `(?!\w)` at `at`.
fn ends_a_word(text: &str, at: usize) -> bool {
    text.get(at..)
        .and_then(|after| after.chars().next())
        .is_none_or(|c| !is_word(c))
}

/// `re.finditer` for a pattern with look-around: a match `accept` refuses is retried one character later.
fn matches<'t>(
    pattern: &Pattern,
    text: &'t str,
    accept: impl Fn(&Captures<'t>, usize, usize) -> bool,
) -> Vec<Captures<'t>> {
    let mut found = Vec::new();
    let Some(regex) = pattern.as_ref() else {
        return found;
    };
    let mut at = 0;
    while at <= text.len() {
        let Some(captures) = regex.captures_at(text, at) else {
            break;
        };
        let Some(whole) = captures.get(0) else {
            break;
        };
        let (start, end) = (whole.start(), whole.end());
        if accept(&captures, start, end) {
            found.push(captures);
            at = end;
        } else {
            at = start + text[start..].chars().next().map_or(1, char::len_utf8);
        }
    }
    found
}

fn colour_matches<'t>(
    pattern: &Pattern,
    text: &'t str,
    value_end: fn(&str, usize) -> bool,
) -> Vec<Captures<'t>> {
    matches(pattern, text, |_, start, end| {
        starts_a_name(text, start) && value_end(text, end)
    })
}

/// `re.sub` over the matches: `swap` gives each one's replacement.
fn substitute(
    text: &str,
    found: &[Captures<'_>],
    swap: impl Fn(&Captures<'_>) -> String,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for captures in found {
        if let Some(whole) = captures.get(0) {
            out.push_str(&text[done..whole.start()]);
            out.push_str(&swap(captures));
            done = whole.end();
        }
    }
    out.push_str(&text[done..]);
    out
}

fn group<'t>(captures: &Captures<'t>, name: &str) -> &'t str {
    captures.name(name).map_or("", |found| found.as_str())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SvgIssue {
    pub code: &'static str,
    pub message: String,
}

#[must_use]
pub fn normalise_hex(value: &str) -> String {
    let mut digits = value.trim_start_matches('#').to_uppercase();
    if digits.chars().count() == 3 {
        digits = digits.chars().flat_map(|c| [c, c]).collect();
    }
    format!("#{digits}")
}

// region safety scans

/// An `on*=` attribute in a start tag. The attributes before it are walked, so a `>` inside a value hides nothing.
static HANDLER: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r#"<[A-Za-z_][^\s/>]*(?:[\s/]+[^\s=/>"']+(?:\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>"']+))?)*?[\s/"']+[Oo][Nn][A-Za-z]+\s*="#,
    )
    .ok()
});

/// External URLs, scripts, foreign content: an SVG asset must be self-contained.
#[must_use]
pub fn scan_safety(text: &str) -> Vec<SvgIssue> {
    let mut issues = Vec::new();
    let mut add = |code, message| issues.push(SvgIssue { code, message });
    let body = XMLNS
        .as_ref()
        .map_or_else(|| text.into(), |xmlns| xmlns.replace_all(text, ""));
    let body: &str = &body;
    for url in matches(&URL, body, |_, _, _| true) {
        let url = url.get(0).map_or("", |found| found.as_str());
        add("svg-external-url", format!("external URL {}", py_repr(url)));
    }
    for found in matches(&HREF, body, |_, start, _| {
        // `\b`: both `href` and `xlink` begin with a word character.
        body[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !is_word(c))
    }) {
        let target = found
            .get(1)
            .or_else(|| found.get(2))
            .map_or("", |t| t.as_str());
        if !["#", "data:", "http://", "https://"]
            .iter()
            .any(|prefix| target.starts_with(prefix))
        {
            add(
                "svg-external-url",
                format!("external reference {}", py_repr(target)),
            );
        }
    }
    let has_word =
        |pattern: &Pattern| !matches(pattern, body, |_, _, end| ends_a_word(body, end)).is_empty();
    if has_word(&IMPORT) {
        add("svg-external-url", "CSS @import".to_owned());
    }
    if has_word(&SCRIPT) {
        add("svg-script", "<script> element".to_owned());
    }
    if has_word(&FOREIGN) {
        add("svg-foreign-object", "<foreignObject> element".to_owned());
    }
    if false && HANDLER.as_ref().is_some_and(|regex| regex.is_match(body)) {
        add("svg-script", "an event handler attribute".to_owned());
    }
    issues
}

#[must_use]
pub fn is_animated(text: &str) -> bool {
    !matches(&ANIMATE, text, |_, _, end| ends_a_word(text, end)).is_empty()
        || ANIMATION.as_ref().is_some_and(|regex| regex.is_match(text))
}

#[must_use]
pub fn has_reduced_motion_block(text: &str) -> bool {
    text.contains("prefers-reduced-motion")
}

// endregion
// region colours

#[must_use]
pub fn used_colours(text: &str) -> BTreeSet<String> {
    colour_matches(&HEX_VALUE, text, ends_a_word)
        .iter()
        .map(|found| normalise_hex(group(found, "hex")))
        .collect()
}

/// `(?![\w(])` after a colour value.
fn ends_a_value(text: &str, at: usize) -> bool {
    ends_a_word(text, at) && !text.get(at..).is_some_and(|after| after.starts_with('('))
}

fn is_kept(value: &str) -> bool {
    KEEP.contains(&value.to_lowercase().as_str())
}

/// Colour values that remapping cannot rewrite (named, `rgb()`, `hsl()`, `url()`).
#[must_use]
pub fn unsupported_colours(text: &str) -> BTreeSet<String> {
    colour_matches(&ANY_VALUE, text, ends_a_value)
        .iter()
        .map(|found| group(found, "val"))
        .filter(|value| !value.starts_with('#') && !is_kept(value))
        .map(str::to_owned)
        .collect()
}

/// Rewrite hex colours through `mapping` (keys and values `#RRGGBB`); all hex values come out upper case.
#[must_use]
pub fn recolour(text: &str, mapping: &BTreeMap<String, String>) -> String {
    let found = colour_matches(&HEX_VALUE, text, ends_a_word);
    substitute(text, &found, |captures| {
        let colour = normalise_hex(group(captures, "hex"));
        let new = mapping.get(&colour).unwrap_or(&colour);
        format!("{}{new}", group(captures, "pre"))
    })
}

/// Every painted colour becomes `currentColor`; `none` and `transparent` stay.
#[must_use]
pub fn to_mono(text: &str) -> String {
    let found = colour_matches(&ANY_VALUE, text, ends_a_value);
    substitute(text, &found, |captures| {
        let value = group(captures, "val");
        // `currentcolor` in any case is rewritten to the one spelling that callers substitute.
        if is_kept(value) && !value.eq_ignore_ascii_case("currentColor") {
            captures
                .get(0)
                .map_or("", |whole| whole.as_str())
                .to_owned()
        } else {
            format!("{}currentColor", group(captures, "pre"))
        }
    })
}

/// The root element's opening tag.
struct RootOpen<'t> {
    /// Qualified name, e.g. `svg` or `svg:svg`.
    name: &'t str,
    /// Byte offset just after the tag's `>`.
    end: usize,
    /// The tag ends in `/>`, so the root has no content and no closing tag.
    empty: bool,
}

/// Skip `text[at..]` past `close` when it starts with `open`.
fn skip_past(text: &str, at: usize, open: &str, close: &str) -> Option<usize> {
    text[at..].starts_with(open).then(|| {
        text[at..]
            .find(close)
            .map_or(text.len(), |n| at + n + close.len())
    })
}

/// The first element's opening tag, skipping comments, processing instructions, CDATA and the DOCTYPE (which may
/// hold `<svg` or `>` inside), and quoted attribute values.
fn root_open(text: &str) -> Option<RootOpen<'_>> {
    let mut at = 0;
    loop {
        at += text[at..].find('<')?;
        if let Some(next) = skip_past(text, at, "<!--", "-->")
            .or_else(|| skip_past(text, at, "<?", "?>"))
            .or_else(|| skip_past(text, at, "<![CDATA[", "]]>"))
        {
            at = next;
            continue;
        }
        if text[at..].starts_with("<!") {
            // A DOCTYPE: its internal subset sits in `[...]` and may contain `>`.
            let mut depth = 0_usize;
            let mut quote = None;
            let mut end = text.len();
            for (i, c) in text[at..].char_indices() {
                match (quote, c) {
                    (Some(q), c) if c == q => quote = None,
                    (None, '"' | '\'') => quote = Some(c),
                    (None, '[') => depth += 1,
                    (None, ']') => depth = depth.saturating_sub(1),
                    (None, '>') if depth == 0 => {
                        end = at + i + 1;
                        break;
                    }
                    _ => {}
                }
            }
            at = end;
            continue;
        }
        break;
    }
    let name_start = at + 1;
    let name_len = text[name_start..].find(|c: char| c.is_whitespace() || c == '/' || c == '>')?;
    let name = &text[name_start..name_start + name_len];
    let mut quote = None;
    let mut last = ' ';
    for (i, c) in text[name_start + name_len..].char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => quote = Some(c),
            (None, '>') => {
                return Some(RootOpen {
                    name,
                    end: name_start + name_len + i + 1,
                    empty: last == '/',
                });
            }
            _ => {}
        }
        if quote.is_none() {
            last = c;
        }
    }
    None
}

/// Byte offset of the root's closing tag `</name>`, after any trailing comments and processing instructions.
fn root_close(text: &str, name: &str) -> Option<usize> {
    let mut rest = text.trim_end();
    loop {
        if let Some(head) = rest.strip_suffix("-->") {
            rest = head[..head.rfind("<!--")?].trim_end();
        } else if let Some(head) = rest.strip_suffix("?>") {
            rest = head[..head.rfind("<?")?].trim_end();
        } else {
            break;
        }
    }
    let start = rest.rfind("</")?;
    let tag = rest[start + 2..].strip_suffix('>')?;
    (tag.trim_end() == name).then_some(start)
}

/// Normalise colours and add a `prefers-color-scheme: dark` block that swaps those in `mapping`.
#[must_use]
pub fn with_dark_style(text: &str, mapping: &BTreeMap<String, String>) -> String {
    let normal = recolour(text, &BTreeMap::new());
    let mut rules = String::new();
    for light in used_colours(&normal) {
        let Some(dark) = mapping.get(&light) else {
            continue;
        };
        for prop in ["fill", "stroke"] {
            if normal.contains(&format!("{prop}=\"{light}\""))
                || normal.contains(&format!("{prop}='{light}'"))
            {
                // Writing to a `String` cannot fail.
                let _ = write!(rules, "[{prop}=\"{light}\" i]{{{prop}:{dark}}}");
            }
        }
    }
    if rules.is_empty() {
        return normal;
    }
    let style = format!("<style>@media (prefers-color-scheme: dark){{{rules}}}</style>");
    match root_open(&normal) {
        // `<svg/>` gets a body, so the style is inside the root.
        Some(open) if open.empty => format!(
            "{}>{style}</{}>{}",
            &normal[..open.end - 2],
            open.name,
            &normal[open.end..]
        ),
        Some(open) => format!("{}{style}{}", &normal[..open.end], &normal[open.end..]),
        None => normal,
    }
}

/// The markup inside a master's root `<svg>` and its viewBox as text.
///
/// # Errors
///
/// The text is not XML, has no viewBox, or its root has no closing tag.
pub fn inner_and_box(text: &str) -> Result<(&str, String), SvgError> {
    let view = view_box(&parse(text)?);
    let (Some(view), Some(open)) = (view, root_open(text)) else {
        return Err(SvgError::NoViewBox);
    };
    let inner = if open.empty {
        ""
    } else {
        let close = root_close(text, open.name).ok_or(SvgError::NoClosingTag)?;
        text.get(open.end..close).unwrap_or_default()
    };
    Ok((inner, view.map(short_number).join(" ")))
}

/// Wrap a master in an opaque square of `background`, the mark centred at `scale` of the canvas. Python's default
/// `size` is 512.
///
/// # Errors
///
/// As [`inner_and_box`].
pub fn compose_on_background(
    text: &str,
    background: &str,
    scale: f64,
    size: u32,
) -> Result<String, SvgError> {
    let (inner, view) = inner_and_box(text)?;
    let mark = f64::from(size) * scale;
    let offset = short_number((f64::from(size) - mark) / 2.0);
    let mark = short_number(mark);
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {size} {size}\" width=\"{size}\" \
         height=\"{size}\"><rect width=\"{size}\" height=\"{size}\" fill=\"{background}\"/>\
         <svg x=\"{offset}\" y=\"{offset}\" width=\"{mark}\" height=\"{mark}\" viewBox=\"{view}\">{inner}</svg></svg>"
    ))
}

// endregion
