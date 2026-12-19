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
mod xml;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::LazyLock;

use regex::{Captures, Regex};

pub use geometry::{Extent, TILE_COVER, measure_extent, tile_fill};
pub use path::{PathError, path_points};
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
        if is_kept(group(captures, "val")) {
            captures
                .get(0)
                .map_or("", |whole| whole.as_str())
                .to_owned()
        } else {
            format!("{}currentColor", group(captures, "pre"))
        }
    })
}

struct SvgOpen<'a> {
    end: usize,
    self_closing: bool,
    tag_name: &'a str,
}

fn skip_doctype(text: &str, start: usize) -> usize {
    let mut rest = &text[start + "<!DOCTYPE".len()..];
    let mut internal = false;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("<!--") {
            rest = after.split_once("-->").map_or("", |(_, tail)| tail);
            continue;
        }
        if let Some(after) = rest.strip_prefix("<?") {
            rest = after.split_once("?>").map_or("", |(_, tail)| tail);
            continue;
        }
        let mut chars = rest.chars();
        match chars.next() {
            None => break,
            Some(quote @ ('"' | '\'')) => {
                rest = chars
                    .as_str()
                    .split_once(quote)
                    .map_or("", |(_, tail)| tail);
                continue;
            }
            Some('[') => internal = true,
            Some(']') => internal = false,
            Some('>') if !internal => return text.len() - chars.as_str().len(),
            Some(_) => {}
        }
        rest = chars.as_str();
    }
    text.len()
}

/// The first `<svg\b[^>]*>` (or `<svg:...>`) outside comments, processing instructions, CDATA, and DOCTYPE.
fn svg_open(text: &str) -> Option<SvgOpen<'_>> {
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        if let Some(after) = rest.strip_prefix("<!--") {
            i = after.find("-->").map_or(text.len(), |rel| i + 4 + rel + 3);
            continue;
        }
        if let Some(after) = rest.strip_prefix("<?") {
            i = after.find("?>").map_or(text.len(), |rel| i + 2 + rel + 2);
            continue;
        }
        if let Some(after) = rest.strip_prefix("<![CDATA[") {
            i = after.find("]]>").map_or(text.len(), |rel| i + 9 + rel + 3);
            continue;
        }
        if rest.starts_with("<!DOCTYPE") {
            i = skip_doctype(text, i);
            continue;
        }
        if rest.starts_with("<svg") {
            let after_svg = i + 4;
            let tag_end = if text[after_svg..].starts_with(':') {
                let name_start = after_svg + 1;
                let name_len = text[name_start..]
                    .char_indices()
                    .find(|&(_, c)| !is_word(c) && c != '-' && c != '.')
                    .map_or(text.len() - name_start, |(offset, _)| offset);
                name_start + name_len
            } else if ends_a_word(text, after_svg) {
                after_svg
            } else {
                i += 4;
                continue;
            };
            let mut quote: Option<u8> = None;
            for (offset, byte) in text[tag_end..].bytes().enumerate() {
                if let Some(q) = quote {
                    if byte == q {
                        quote = None;
                    }
                } else {
                    match byte {
                        b'"' | b'\'' => quote = Some(byte),
                        b'>' => {
                            let close = tag_end + offset;
                            let self_closing =
                                close > tag_end && text.as_bytes().get(close - 1) == Some(&b'/');
                            return Some(SvgOpen {
                                end: close + 1,
                                self_closing,
                                tag_name: &text[i + 1..tag_end],
                            });
                        }
                        _ => {}
                    }
                }
            }
            return None;
        }
        if rest.starts_with('<') {
            i += 1;
        } else if let Some(rel) = rest.find('<') {
            i += rel;
        } else {
            break;
        }
    }
    None
}

fn find_closing_tag(text: &str, tag_name: &str) -> Option<usize> {
    let prefix = format!("</{tag_name}");
    text.rmatch_indices(&prefix).find_map(|(at, _)| {
        let rest = &text[at + prefix.len()..];
        let after = rest.trim_start_matches(|c: char| c.is_ascii_whitespace());
        after.starts_with('>').then_some(at)
    })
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
            if normal.contains(&format!("{prop}=\"{light}\"")) {
                // Writing to a `String` cannot fail.
                let _ = write!(rules, "[{prop}=\"{light}\" i]{{{prop}:{dark}}}");
            }
        }
    }
    if rules.is_empty() {
        return normal;
    }
    let style = format!("<style>@media (prefers-color-scheme: dark){{{rules}}}</style>");
    match svg_open(&normal) {
        Some(open) => format!("{}{style}{}", &normal[..open.end], &normal[open.end..]),
        None => normal,
    }
}

/// The markup inside a master's root `<svg>` and its viewBox as text.
///
/// # Errors
///
/// The text is not XML, has no viewBox, or has no `</svg>`.
pub fn inner_and_box(text: &str) -> Result<(&str, String), SvgError> {
    let view = view_box(&parse(text)?);
    let (Some(view), Some(open)) = (view, svg_open(text)) else {
        return Err(SvgError::NoViewBox);
    };
    let box_text = view.map(short_number).join(" ");
    if open.self_closing {
        return Ok(("", box_text));
    }
    let close = find_closing_tag(text, open.tag_name).ok_or(SvgError::NoClosingTag)?;
    // Python's slice is empty when the last closing tag comes before the opening tag ends.
    let inner = text.get(open.end..close).unwrap_or_default();
    Ok((inner, box_text))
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
