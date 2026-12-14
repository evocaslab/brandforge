//! The element tree the helpers read, as `ElementTree` behind `defusedxml` gives it: names are `{namespace}local`,
//! entity declarations are refused.
//!
//! `roxmltree` refuses every DTD unless `allow_dtd` is set; it is set (designer tools write a DOCTYPE) and entity
//! declarations are looked for first, because the crate has no hook for them.

use std::fmt;
use std::sync::LazyLock;

use regex::Regex;
use roxmltree::{Document, Node, ParsingOptions};

/// Deeper documents are refused: the tree is walked by recursion, and Python's walk fails near the same depth.
const MAX_DEPTH: usize = 1000;

/// Python's `_NUMBER`.
pub(super) const NUMBER: &str = r"[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?";

static NUMBERS: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(NUMBER).ok());
static LEADING: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(&format!("^(?:{NUMBER})")).ok());
static DIGIT: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"^\d").ok());

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SvgError {
    /// Not well-formed XML (Python's `ParseError`, worded by `roxmltree`).
    Xml(String),
    /// The DTD declares an entity (`defusedxml`'s `EntitiesForbidden`).
    Entities,
    TooDeep,
    NoViewBox,
    /// No `</svg>` to close the root: Python's `str.rindex` fails.
    NoClosingTag,
}

impl fmt::Display for SvgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Xml(message) => f.write_str(message),
            Self::Entities => f.write_str("entity declarations are forbidden"),
            Self::TooDeep => write!(f, "elements nest deeper than {MAX_DEPTH}"),
            Self::NoViewBox => f.write_str("master has no viewBox"),
            Self::NoClosingTag => f.write_str("substring not found"),
        }
    }
}

impl std::error::Error for SvgError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    pub tag: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<Element>,
}

impl Element {
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

fn qualified(namespace: Option<&str>, name: &str) -> String {
    match namespace {
        Some(uri) if !uri.is_empty() => format!("{{{uri}}}{name}"),
        _ => name.to_owned(),
    }
}

fn element(node: Node<'_, '_>, depth: usize) -> Result<Element, SvgError> {
    if depth > MAX_DEPTH {
        return Err(SvgError::TooDeep);
    }
    let name = node.tag_name();
    Ok(Element {
        tag: qualified(name.namespace(), name.name()),
        attributes: node
            .attributes()
            .map(|a| (qualified(a.namespace(), a.name()), a.value().to_owned()))
            .collect(),
        children: node
            .children()
            .filter(Node::is_element)
            .map(|child| element(child, depth + 1))
            .collect::<Result<_, _>>()?,
    })
}

/// Text after the first `end`, or nothing when there is none.
fn skip_past<'t>(text: &'t str, end: &str) -> &'t str {
    text.split_once(end).map_or("", |(_, after)| after)
}

/// Whether the DOCTYPE's internal subset declares an entity, comments, instructions and quoted text aside.
fn declares_entity(text: &str) -> bool {
    let mut rest = text.strip_prefix('\u{feff}').unwrap_or(text);
    loop {
        rest = rest.trim_start();
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = skip_past(comment, "-->");
        } else if let Some(instruction) = rest.strip_prefix("<?") {
            rest = skip_past(instruction, "?>");
        } else {
            break;
        }
    }
    let Some(mut rest) = rest.strip_prefix("<!DOCTYPE") else {
        return false;
    };
    let mut internal = false;
    loop {
        if rest.starts_with("<!ENTITY") {
            return true;
        }
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = skip_past(comment, "-->");
            continue;
        }
        if let Some(instruction) = rest.strip_prefix("<?") {
            rest = skip_past(instruction, "?>");
            continue;
        }
        let mut chars = rest.chars();
        match chars.next() {
            None => return false,
            Some(quote @ ('"' | '\'')) => {
                rest = chars
                    .as_str()
                    .split_once(quote)
                    .map_or("", |(_, after)| after);
                continue;
            }
            Some('[') => internal = true,
            Some(']') => internal = false,
            Some('>') if !internal => return false,
            Some(_) => {}
        }
        rest = chars.as_str();
    }
}

/// Parse SVG text with a safe parser.
///
/// # Errors
///
/// Bad XML, an entity declaration, or elements nested too deep.
pub fn parse(text: &str) -> Result<Element, SvgError> {
    if declares_entity(text) {
        return Err(SvgError::Entities);
    }
    let options = ParsingOptions {
        allow_dtd: true,
        ..ParsingOptions::default()
    };
    let document = Document::parse_with_options(text, options)
        .map_err(|error| SvgError::Xml(error.to_string()))?;
    element(document.root_element(), 1)
}

/// The name without its namespace.
#[must_use]
pub fn local(tag: &str) -> &str {
    tag.rsplit_once('}').map_or(tag, |(_, name)| name)
}

/// `float()` of a number token, which may hold digits of any script.
pub(super) fn float(token: &str) -> Option<f64> {
    if token.is_ascii() {
        return token.parse().ok();
    }
    let is_digit = |code: u32| {
        let mut buffer = [0; 4];
        char::from_u32(code).is_some_and(|c| {
            DIGIT
                .as_ref()
                .is_some_and(|digit| digit.is_match(c.encode_utf8(&mut buffer)))
        })
    };
    let ascii: String = token
        .chars()
        .map(|c| {
            let code = u32::from(c);
            if c.is_ascii() || !is_digit(code) {
                return c;
            }
            // Decimal digits come in runs of ten that start at zero.
            let before = (1..=code).take_while(|&n| is_digit(code - n)).count();
            u32::try_from(before % 10)
                .ok()
                .and_then(|value| char::from_digit(value, 10))
                .unwrap_or(c)
        })
        .collect();
    ascii.parse().ok()
}

/// Every number in the text.
pub(super) fn numbers(text: &str) -> Vec<f64> {
    NUMBERS.as_ref().map_or_else(Vec::new, |regex| {
        regex
            .find_iter(text)
            .filter_map(|found| float(found.as_str()))
            .collect()
    })
}

/// Python's `str.strip`.
pub(super) fn strip(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c))
}

/// The number the stripped text begins with.
pub(super) fn leading_number(text: &str) -> Option<f64> {
    float(LEADING.as_ref()?.find(strip(text))?.as_str())
}

#[must_use]
pub fn view_box(root: &Element) -> Option<[f64; 4]> {
    <[f64; 4]>::try_from(numbers(root.get("viewBox")?)).ok()
}
