//! The text of a lockup master drawn as paths from the kit's font, so it does not depend on the viewer's fonts.
//!
//! Port of `src/brandforge/lockup.py`; `tests/parity_banner.rs` compares it with vectors the Python reference
//! computes. `build` writes the outlined file to `generated/<id>.svg` and derives the lockup's variants from it. The
//! font is chosen as for the banner ([`load_faces`]), here by each element's `font-weight`. Only plain `<text>` is
//! drawn (`x`, `y`, `font-size` and `text-anchor` on the element itself, no nested elements); anything else, no
//! usable font file or a missing glyph keeps the whole file as it is, with the reason in the result.
//!
//! Differences from Python:
//!
//! - `html.unescape` knows the numeric references and 30 common named ones ([`unescape`]); Python knows 2231 names,
//!   and an unknown name stays as written here, as it does there.
//! - Numbers and `font-weight` digits are ASCII only (Python's `\d` and `isdigit` also take other scripts' digits).
//! - A font whose outlines this port cannot draw (see [`crate::glyphs`]) gives an `unsupported` reason, where
//!   Python would draw it.
//! - The `AFTER_LOAD` hook `_mark` (it flags lockup assets whose master is drawn as paths) belongs to the loader's
//!   asset state and is not ported here.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use indexmap::IndexMap;
use regex::Regex;

use crate::banner::{Face, html_escape, is_space, load_faces};
use crate::fonts::locate;
use crate::model::{Asset, Brand, Form};

static TEXT: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?s)<text\b(?P<attrs>[^>]*?)(?:/>|>(?P<body>.*?)</text\s*>)").ok()
});
static ATTR: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r#"([\w:.-]+)\s*=\s*(?:"([^"]*)"|'([^']*)')"#).ok());
static ROOT: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"<svg\b[^>]*>").ok());
static NUMBER: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^[-+]?(?:[0-9]+\.?[0-9]*|\.[0-9]+)(?:px)?$").ok());
/// Layout set where this module does not look: on a parent element.
static INHERITED: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"<(?:svg|g)\b[^>]*\s(?:text-anchor|letter-spacing|font-size)\s*=").ok()
});
static STYLE: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?s)<style\b[^>]*>(.*?)</style\s*>").ok());

/// What this module does not draw, in the order Python reports the first (sorted).
const UNSUPPORTED: [&str; 11] = [
    "alignment-baseline",
    "direction",
    "dominant-baseline",
    "dx",
    "dy",
    "letter-spacing",
    "rotate",
    "style",
    "textLength",
    "word-spacing",
    "writing-mode",
];
/// Attributes the path replaces (and every `font-*` one).
const CONSUMED: [&str; 4] = ["x", "y", "text-anchor", "xml:space"];

/// The outlined text, or the input unchanged with the reason.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outline {
    /// The outlined text, or the input unchanged when any problem is set.
    pub svg: String,
    pub no_font: bool,
    /// Characters the font has no glyph for.
    pub missing: String,
    /// What in the markup this module cannot draw.
    pub unsupported: String,
}

impl Outline {
    fn kept(svg: &str) -> Self {
        Self {
            svg: svg.to_owned(),
            ..Self::default()
        }
    }
}

/// The reason to leave `<text>` alone.
#[derive(Default)]
struct Keep {
    no_font: bool,
    missing: String,
    unsupported: String,
}

impl Keep {
    fn unsupported(reason: impl Into<String>) -> Self {
        Self {
            unsupported: reason.into(),
            ..Self::default()
        }
    }
}

/// `html.escape`-free numbers: one number, optionally `px`, from a `<text>` attribute.
fn number(
    attrs: &IndexMap<String, String>,
    name: &str,
    default: Option<&str>,
) -> Result<f64, Keep> {
    let reason = || Keep::unsupported(format!("{name} must be one number on the <text> element"));
    let raw = attrs
        .get(name)
        .map(String::as_str)
        .or(default)
        .ok_or_else(reason)?;
    let raw = raw.trim();
    let fits = NUMBER.as_ref().is_some_and(|re| re.is_match(raw));
    if !fits {
        return Err(reason());
    }
    raw.strip_suffix("px")
        .unwrap_or(raw)
        .parse::<f64>()
        .map_err(|_| reason())
}

/// `text` cut into runs per font file: a character stays in the current file while that file has it.
fn runs<'a>(faces: &'a [Face], text: &str) -> Vec<(&'a Face, String)> {
    let mut out: Vec<(&Face, String)> = Vec::new();
    for ch in text.chars() {
        if let Some((face, run)) = out.last_mut()
            && face.has(ch)
        {
            run.push(ch);
        } else {
            let face = faces.iter().find(|face| face.has(ch)).or(faces.first());
            if let Some(face) = face {
                out.push((face, ch.to_string()));
            }
        }
    }
    out
}

/// The `<path>` for one `<text>` element, and its text.
fn path(
    kit: &Path,
    brand: &Brand,
    attr_text: &str,
    body: Option<&str>,
) -> Result<(String, String), Keep> {
    let mut attrs: IndexMap<String, String> = IndexMap::new();
    if let Some(attr) = ATTR.as_ref() {
        for caps in attr.captures_iter(attr_text) {
            let value = caps
                .get(2)
                .or_else(|| caps.get(3))
                .map_or("", |m| m.as_str());
            attrs.insert(caps[1].to_owned(), value.to_owned());
        }
    }
    let body = body.unwrap_or("");
    if body.contains('<') {
        return Err(Keep::unsupported("an element inside <text>"));
    }
    if let Some(bad) = UNSUPPORTED.iter().find(|name| attrs.contains_key(**name)) {
        return Err(Keep::unsupported(format!("attribute {bad}")));
    }
    let text = unescape(body)
        .split(is_space)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if text.is_empty() {
        return Ok((String::new(), String::new()));
    }
    let size = number(&attrs, "font-size", None)?;
    let x = number(&attrs, "x", Some("0"))?;
    let y = number(&attrs, "y", Some("0"))?;
    let anchor = match attrs.get("text-anchor").map_or("start", String::as_str) {
        "start" => Some(0.0),
        "middle" => Some(0.5),
        "end" => Some(1.0),
        _ => None,
    };
    let target = match attrs.get("font-weight").map_or("normal", String::as_str) {
        "normal" => Some(400),
        "bold" => Some(700),
        digits if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) => {
            Some(digits.parse::<i64>().unwrap_or(i64::MAX))
        }
        _ => None,
    };
    let (Some(anchor), Some(target)) = (anchor, target) else {
        return Err(Keep::unsupported("text-anchor or font-weight value"));
    };
    let faces = load_faces(kit, brand, target);
    if faces.is_empty() {
        return Err(Keep {
            no_font: true,
            ..Keep::default()
        });
    }
    let mut missing = String::new();
    for ch in text.chars() {
        if !is_space(ch) && !faces.iter().any(|face| face.has(ch)) && !missing.contains(ch) {
            missing.push(ch);
        }
    }
    if !missing.is_empty() {
        return Err(Keep {
            missing,
            ..Keep::default()
        });
    }
    let drawn = draw(&faces, &text, size, x, y, anchor)
        .map_err(|error| Keep::unsupported(error.to_string()))?;
    let mut kept = String::new();
    for (name, value) in &attrs {
        if !CONSUMED.contains(&name.as_str()) && !name.starts_with("font") {
            // Writing to a `String` cannot fail.
            let _ = write!(kept, " {name}=\"{}\"", value.replace('"', "&quot;"));
        }
    }
    Ok((format!("<path{kept} d=\"{drawn}\"/>"), text))
}

fn draw(
    faces: &[Face],
    text: &str,
    size: f64,
    x: f64,
    y: f64,
    anchor: f64,
) -> Result<String, crate::glyphs::FontError> {
    let runs = runs(faces, text);
    let mut total = 0.0;
    for (face, run) in &runs {
        total += face.width(run, size)?;
    }
    let mut cursor = x - anchor * total;
    let mut data = String::new();
    for (face, run) in &runs {
        data.push_str(&face.path(run, size, cursor, y)?);
        cursor += face.width(run, size)?;
    }
    Ok(data)
}

/// `svg` with `role="img"` on the root, and a label and title when it has none.
fn named(svg: &str, name: &str) -> String {
    let Some(root) = ROOT.as_ref().and_then(|re| re.find(svg)) else {
        return svg.to_owned();
    };
    let opening = root.as_str();
    let label = html_escape(name);
    let mut added = if opening.contains("role=") {
        String::new()
    } else {
        " role=\"img\"".to_owned()
    };
    let mut title = String::new();
    if !opening.contains("aria-label") && !svg.contains("<title") {
        // Writing to a `String` cannot fail.
        let _ = write!(added, " aria-label=\"{label}\"");
        title = format!("<title>{label}</title>");
    }
    let (head, tail) = opening.split_at("<svg".len());
    format!(
        "{}{head}{added}{tail}{title}{}",
        &svg[..root.start()],
        &svg[root.end()..]
    )
}

/// Every `<text>` of `svg` as paths; unchanged (with the reason) when one of them cannot be drawn.
#[must_use]
pub fn outline(kit: &Path, brand: &Brand, svg: &str) -> Outline {
    let Some(text) = TEXT.as_ref() else {
        return Outline::kept(svg);
    };
    if !text.is_match(svg) {
        return Outline::kept(svg);
    }
    let in_css = STYLE.as_ref().is_some_and(|style| {
        style
            .captures_iter(svg)
            .any(|caps| caps.get(1).is_some_and(|css| css_layout(css.as_str())))
    });
    if INHERITED.as_ref().is_some_and(|re| re.is_match(svg)) || in_css {
        return Outline {
            unsupported: "font size or text layout set on a parent element or in CSS".to_owned(),
            ..Outline::kept(svg)
        };
    }
    let mut texts: Vec<String> = Vec::new();
    let mut out = String::new();
    let mut last = 0;
    for caps in text.captures_iter(svg) {
        let (Some(whole), Some(attrs)) = (caps.get(0), caps.name("attrs")) else {
            continue;
        };
        match path(
            kit,
            brand,
            attrs.as_str(),
            caps.name("body").map(|m| m.as_str()),
        ) {
            Ok((drawn, words)) => {
                out.push_str(&svg[last..whole.start()]);
                out.push_str(&drawn);
                texts.push(words);
                last = whole.end();
            }
            Err(keep) => {
                return Outline {
                    svg: svg.to_owned(),
                    no_font: keep.no_font,
                    missing: keep.missing,
                    unsupported: keep.unsupported,
                };
            }
        }
    }
    out.push_str(&svg[last..]);
    let label = texts
        .iter()
        .filter(|words| !words.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(" ");
    Outline::kept(&named(&out, &label))
}

/// Whether a style sheet sets layout this module does not look at: `_CSS_LAYOUT` of Python, by hand because the
/// `regex` crate has no look-around:
/// `(?<![-\w.#])(?:text|tspan)(?![-\w])[^{};]*\{|font-size|letter-spacing|text-anchor`.
fn css_layout(css: &str) -> bool {
    if ["font-size", "letter-spacing", "text-anchor"]
        .iter()
        .any(|word| css.contains(word))
    {
        return true;
    }
    let word_char = |ch: char| ch == '_' || ch.is_alphanumeric();
    let chars: Vec<char> = css.chars().collect();
    for (at, _) in chars.iter().enumerate() {
        for word in ["text", "tspan"] {
            let end = at + word.chars().count();
            let Some(slice) = chars.get(at..end) else {
                continue;
            };
            if !slice.iter().copied().eq(word.chars()) {
                continue;
            }
            let before_ok = at == 0
                || chars
                    .get(at - 1)
                    .is_none_or(|&ch| !(ch == '-' || ch == '.' || ch == '#' || word_char(ch)));
            let after_ok = chars
                .get(end)
                .is_none_or(|&ch| !(ch == '-' || word_char(ch)));
            if !(before_ok && after_ok) {
                continue;
            }
            let rest = chars.get(end..).unwrap_or_default();
            if rest.iter().find(|&&ch| matches!(ch, '{' | '}' | ';')) == Some(&'{') {
                return true;
            }
        }
    }
    false
}

/// Whether `svg` has a `<text>` element.
#[must_use]
pub fn has_text(svg: &str) -> bool {
    TEXT.as_ref().is_some_and(|re| re.is_match(svg))
}

/// `(file, result)` for each master of a lockup asset that has `<text>`; empty for other forms.
#[must_use]
pub fn of_asset(kit: &Path, brand: &Brand, asset: &Asset) -> Vec<(String, Outline)> {
    // A generated wordmark has no `<text>`.
    if asset.form != Form::Lockup || brand.made.contains_key(&asset.path) {
        return Vec::new();
    }
    [Some(&asset.path), asset.dark_path.as_ref()]
        .into_iter()
        .flatten()
        .filter_map(|rel| {
            // `check` and `build` report an unreadable master themselves.
            let svg = locate(kit, rel, &brand.family_dirs)
                .and_then(|path| fs::read_to_string(path).ok())
                .unwrap_or_default();
            has_text(&svg).then(|| (rel.clone(), outline(kit, brand, &svg)))
        })
        .collect()
}

/// `svg` (a master of `asset`) as `build` uses it: a lockup's text as paths when it can be drawn.
#[must_use]
pub fn drawn(kit: &Path, brand: &Brand, asset: &Asset, svg: &str) -> String {
    if asset.form == Form::Lockup {
        outline(kit, brand, svg).svg
    } else {
        svg.to_owned()
    }
}

// region html.unescape

/// Named references: (name, text, also valid without the closing `;`).
const NAMED: [(&str, &str, bool); 36] = [
    ("amp", "&", true),
    ("AMP", "&", true),
    ("lt", "<", true),
    ("LT", "<", true),
    ("gt", ">", true),
    ("GT", ">", true),
    ("quot", "\"", true),
    ("QUOT", "\"", true),
    ("COPY", "\u{a9}", true),
    ("REG", "\u{ae}", true),
    ("apos", "'", false),
    ("nbsp", "\u{a0}", true),
    ("copy", "\u{a9}", true),
    ("reg", "\u{ae}", true),
    ("shy", "\u{ad}", true),
    ("deg", "\u{b0}", true),
    ("plusmn", "\u{b1}", true),
    ("sect", "\u{a7}", true),
    ("para", "\u{b6}", true),
    ("cent", "\u{a2}", true),
    ("pound", "\u{a3}", true),
    ("yen", "\u{a5}", true),
    ("laquo", "\u{ab}", true),
    ("raquo", "\u{bb}", true),
    ("middot", "\u{b7}", true),
    ("times", "\u{d7}", true),
    ("mdash", "\u{2014}", false),
    ("ndash", "\u{2013}", false),
    ("hellip", "\u{2026}", false),
    ("lsquo", "\u{2018}", false),
    ("rsquo", "\u{2019}", false),
    ("ldquo", "\u{201c}", false),
    ("rdquo", "\u{201d}", false),
    ("trade", "\u{2122}", false),
    ("bull", "\u{2022}", false),
    ("euro", "\u{20ac}", false),
];

/// Windows-1252 text for the references 0x80..=0x9f (the HTML5 rule), 0 where the code point stays itself.
const CP1252: [char; 32] = [
    '\u{20ac}', '\u{81}', '\u{201a}', '\u{192}', '\u{201e}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{2c6}', '\u{2030}', '\u{160}', '\u{2039}', '\u{152}', '\u{8d}', '\u{17d}', '\u{8f}',
    '\u{90}', '\u{2018}', '\u{2019}', '\u{201c}', '\u{201d}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{2dc}', '\u{2122}', '\u{161}', '\u{203a}', '\u{153}', '\u{9d}', '\u{17e}', '\u{178}',
];

/// What a numeric character reference stands for (`html._replace_charref`).
fn numeric(code: Option<u32>) -> String {
    const REPLACEMENT: char = '\u{fffd}';
    let Some(code) = code else {
        return REPLACEMENT.to_string();
    };
    match code {
        0x0d => "\r".to_owned(),
        0x80..=0x9f => {
            let index = usize::try_from(code - 0x80).unwrap_or(0);
            CP1252.get(index).map(char::to_string).unwrap_or_default()
        }
        0 | 0xd800..=0xdfff | 0x0011_0000.. => REPLACEMENT.to_string(),
        0x1..=0x8 | 0xb | 0xe..=0x1f | 0x7f | 0xfdd0..=0xfdef => String::new(),
        other if other & 0xfffe == 0xfffe => String::new(),
        other => char::from_u32(other).map(String::from).unwrap_or_default(),
    }
}

/// The text of a named reference (with its `;` when it came with one), by `html.unescape`'s rules: the whole name,
/// else the longest legacy name (no `;` needed) it starts with, whose rest stays as text.
fn named_reference(name: &str, semicolon: bool) -> Option<String> {
    let whole = NAMED
        .iter()
        .find(|(known, _, legacy)| *known == name && (semicolon || *legacy));
    if let Some((_, text, _)) = whole {
        return Some((*text).to_owned());
    }
    let tail = if semicolon { ";" } else { "" };
    let chars: Vec<char> = name.chars().collect();
    for cut in (2..chars.len()).rev() {
        let head: String = chars[..cut].iter().collect();
        if let Some((_, text, _)) = NAMED
            .iter()
            .find(|(known, _, legacy)| *legacy && *known == head)
        {
            let rest: String = chars[cut..].iter().collect();
            return Some(format!("{text}{rest}{tail}"));
        }
    }
    None
}

/// `html.unescape` for the references in [`NAMED`] and every numeric one.
#[must_use]
pub fn unescape(text: &str) -> String {
    if !text.contains('&') {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut at = 0;
    while at < chars.len() {
        let ch = chars[at];
        if ch != '&' {
            out.push(ch);
            at += 1;
            continue;
        }
        let rest = &chars[at + 1..];
        let (replacement, used) = reference(rest);
        if let Some(text) = replacement {
            out.push_str(&text);
            at += 1 + used;
        } else {
            out.push('&');
            at += 1;
        }
    }
    out
}

/// The reference at the start of `rest` (after the `&`): its text and the characters it used.
fn reference(rest: &[char]) -> (Option<String>, usize) {
    if rest.first() == Some(&'#') {
        let hex = matches!(rest.get(1), Some('x' | 'X'));
        let start = if hex { 2 } else { 1 };
        let radix = if hex { 16 } else { 10 };
        let digits: String = rest[start.min(rest.len())..]
            .iter()
            .take_while(|ch| ch.is_digit(radix) && ch.is_ascii())
            .collect();
        if digits.is_empty() {
            return (None, 0);
        }
        let semicolon = rest.get(start + digits.len()) == Some(&';');
        let code = u32::from_str_radix(&digits, radix).ok();
        return (
            Some(numeric(code)),
            start + digits.len() + usize::from(semicolon),
        );
    }
    let name: String = rest
        .iter()
        .take(32)
        .take_while(|ch| !matches!(ch, '\t' | '\n' | '\u{c}' | ' ' | '<' | '&' | '#' | ';'))
        .collect();
    if name.is_empty() {
        return (None, 0);
    }
    let length = name.chars().count();
    let semicolon = rest.get(length) == Some(&';');
    let used = length + usize::from(semicolon);
    (named_reference(&name, semicolon), used)
}

// endregion
