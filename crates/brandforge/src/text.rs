//! Formatting that must read the same as the Python tool: `repr` of strings and lists, `{:g}` numbers, and
//! `json.dumps` strings.

use std::fmt::Write as _;
use std::sync::LazyLock;

use regex::Regex;

/// Python's `\w` and `\s` for a `str` pattern as `regex` classes (its `\w` and `\s` differ).
pub const WORD: &str = r"[\p{L}\p{N}_]";
pub const SPACE: &str = r"[\s\x1c-\x1f]";

/// `str.isspace` of one character.
#[must_use]
pub fn py_space(c: char) -> bool {
    c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)
}

/// `str.strip()`.
#[must_use]
pub fn strip(text: &str) -> &str {
    text.trim_matches(py_space)
}

/// `str.split()` without an argument.
pub fn split_words(text: &str) -> impl Iterator<Item = &str> {
    text.split(py_space).filter(|word| !word.is_empty())
}

/// `str.isprintable` of one character: no "other" or separator category, the ASCII space aside.
fn is_printable(c: char) -> bool {
    static HIDDEN: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"^[\p{C}\p{Z}]").ok());
    let mut buffer = [0; 4];
    c == ' '
        || !HIDDEN
            .as_ref()
            .is_some_and(|hidden| hidden.is_match(c.encode_utf8(&mut buffer)))
}

/// `repr(str)`: single quotes, double quotes when the text has a single quote and no double quote.
#[must_use]
pub fn py_repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::from(quote);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if is_printable(c) => out.push(c),
            c => {
                let code = u32::from(c);
                // Writing to a String cannot fail.
                let _ = match code {
                    0..=0xFF => write!(out, "\\x{code:02x}"),
                    0x100..=0xFFFF => write!(out, "\\u{code:04x}"),
                    _ => write!(out, "\\U{code:08x}"),
                };
            }
        }
    }
    out.push(quote);
    out
}

/// `repr(list[str])`.
#[must_use]
pub fn py_list<'a>(items: impl IntoIterator<Item = &'a str>) -> String {
    let parts: Vec<String> = items.into_iter().map(py_repr).collect();
    format!("[{}]", parts.join(", "))
}

/// `{:g}`: six significant digits, no trailing zeros, an exponent below 1e-4 and from 1e6.
#[must_use]
pub fn short_number(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_owned();
    }
    // The exponent form counts significant digits.
    let text = format!("{value:.5e}");
    let Some((mantissa, exponent)) = split_exponent(&text) else {
        return text;
    };
    if (-4..6).contains(&exponent) {
        return format!("{}", text.parse().unwrap_or(value));
    }
    let mantissa = mantissa.trim_end_matches('0').trim_end_matches('.');
    with_exponent(mantissa, exponent)
}

/// `repr(float)`, which `str` and f-strings use too: the shortest digits, with `.0` on a whole number and an exponent
/// below 1e-4 and from 1e16.
#[must_use]
pub fn py_float(value: f64) -> String {
    let text = format!("{value:e}");
    match split_exponent(&text) {
        Some((mantissa, exponent)) if !(-4..16).contains(&exponent) => {
            with_exponent(mantissa, exponent)
        }
        _ => format!("{value:?}"),
    }
}

fn split_exponent(text: &str) -> Option<(&str, i32)> {
    let (mantissa, exponent) = text.split_once('e')?;
    Some((mantissa, exponent.parse().ok()?))
}

fn with_exponent(mantissa: &str, exponent: i32) -> String {
    let sign = if exponent < 0 { '-' } else { '+' };
    format!("{mantissa}e{sign}{:02}", exponent.unsigned_abs())
}

/// `posixpath.normpath` of a relative path.
#[must_use]
pub fn normpath(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|&last| last != "..") => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    if parts.is_empty() {
        ".".to_owned()
    } else {
        parts.join("/")
    }
}

/// `posixpath.relpath(path, start)` for two relative paths, `start` one directory that does not climb.
#[must_use]
pub fn relative_to(path: &str, start: &str) -> String {
    let path = normpath(path);
    let parts: Vec<&str> = path.split('/').filter(|&part| part != ".").collect();
    let above = parts.iter().take_while(|&&part| part == "..").count();
    let common = usize::from(above == 0 && parts.first() == Some(&start));
    let climb = if above == 0 { 1 - common } else { 1 + above };
    let mut out = vec![".."; climb];
    out.extend(parts.iter().skip(above + common));
    if out.is_empty() {
        ".".to_owned()
    } else {
        out.join("/")
    }
}

/// `str.casefold()` for sorting and comparing words: upper case, then lower case, one character at a time.
#[must_use]
pub fn casefold(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            // The capital sharp s has no longer upper-case form to go through.
            'ß' | 'ẞ' => out.push_str("ss"),
            c => out.extend(c.to_uppercase().flat_map(char::to_lowercase)),
        }
    }
    out
}

/// A string as Python's `json.dumps` writes it (`ensure_ascii`).
#[must_use]
pub fn json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (' '..='~').contains(&c) => out.push(c),
            c => {
                let mut units = [0_u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    // Writing to a String cannot fail.
                    let _ = write!(out, "\\u{unit:04x}");
                }
            }
        }
    }
    out.push('"');
    out
}
