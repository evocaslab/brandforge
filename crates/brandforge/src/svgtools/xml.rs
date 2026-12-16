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
        .map_err(|error| SvgError::Xml(expat_message(text, &error)))?;
    element(document.root_element(), 1)
}

/// `expat`'s position text: the 1-based line and the 0-based column in bytes of the line.
fn expat_at(message: &str, line: u32, column: usize) -> String {
    format!("{message}: line {line}, column {column}")
}

/// The byte column (0-based) of a `roxmltree` position, whose column counts characters from 1.
fn byte_column(text: &str, pos: roxmltree::TextPos) -> usize {
    let row = usize::try_from(pos.row).unwrap_or(1).saturating_sub(1);
    let chars = usize::try_from(pos.col).unwrap_or(1).saturating_sub(1);
    text.split('\n').nth(row).map_or(0, |line| {
        line.char_indices()
            .nth(chars)
            .map_or(line.len(), |(at, _)| at)
    })
}

/// The error worded the way Python's `expat` words it (`ParseError.msg` plus its position), for the mistakes it names
/// the same: a mismatched close tag, no element, junk after the root, a duplicate attribute, an unbound prefix, an
/// undefined entity, a syntax error, an unclosed token and an invalid token. Other errors keep `roxmltree`'s own words.
///
/// The two parsers stop at slightly different places, so each column is moved by the offset seen in the parity
/// vectors (`tests/check_cases.py`): a close tag is reported after its `</`, an unbound prefix at its `<`.
fn expat_message(text: &str, error: &roxmltree::Error) -> String {
    use roxmltree::Error as E;
    let pos = error.pos();
    let column = byte_column(text, pos);
    match error {
        E::UnexpectedCloseTag(..) => expat_at("mismatched tag", pos.row, column + 2),
        E::DuplicatedAttribute(..) => expat_at("duplicate attribute", pos.row, column),
        E::UnknownNamespace(..) => expat_at("unbound prefix", pos.row, column.saturating_sub(1)),
        E::UnknownEntityReference(..) => expat_at("undefined entity", pos.row, column),
        E::InvalidAttributeValue(_)
        | E::InvalidName(_)
        | E::InvalidChar(..)
        | E::InvalidChar2(..)
        | E::InvalidString(..) => expat_at("not well-formed (invalid token)", pos.row, column),
        E::UnknownToken(_) => {
            let before = text
                .split('\n')
                .take(usize::try_from(pos.row).unwrap_or(1).saturating_sub(1))
                .map(|line| line.len() + 1)
                .sum::<usize>()
                + column;
            let root_before = text.get(..before).is_some_and(|head| head.contains('<'));
            let message = if root_before {
                "junk after document element"
            } else {
                "syntax error"
            };
            expat_at(message, pos.row, column)
        }
        E::NoRootNode | E::UnclosedRootNode => {
            let lines = text.split('\n').collect::<Vec<_>>();
            let end_row = u32::try_from(lines.len()).unwrap_or(1);
            let end_column = lines.last().map_or(0, |line| line.len());
            // An open `<` with no `>` after it is an unclosed token, found at that `<`.
            match text.rfind('<').filter(|at| !text[*at..].contains('>')) {
                Some(at) => {
                    let head = &text[..at];
                    let row = u32::try_from(head.matches('\n').count() + 1).unwrap_or(1);
                    let start = head.rfind('\n').map_or(0, |nl| nl + 1);
                    expat_at("unclosed token", row, at - start)
                }
                None => expat_at("no element found", end_row, end_column),
            }
        }
        _ => error.to_string(),
    }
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
