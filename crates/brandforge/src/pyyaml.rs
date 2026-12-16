//! Writing YAML exactly as `yaml.safe_dump(data, sort_keys=False, allow_unicode=True, width=1000)` does, so that
//! exported files are the same bytes in both implementations. No Rust YAML library quotes and folds as `PyYAML` does.
//!
//! Port of the parts of `PyYAML` 6's `emitter.py` and `resolver.py` that a document of mappings, lists and plain values
//! reaches: block style (empty collections as `{}` / `[]`), indent 2, plain, single- and double-quoted scalars,
//! `? ` keys for long or multi-line keys. `PyYAML` writes `&id001` anchors for an object used twice; the documents here
//! never share one. `tests/parity_export.rs` compares the output with `PyYAML`'s.

use std::fmt::Write as _;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use crate::text::py_float;

const WIDTH: usize = 1000;
const INDENT: usize = 2;
/// `PyYAML` counts the tag `!!str` into a simple key's length, which must stay under this.
const SIMPLE_KEY: usize = 128 - "!!str".len();

/// A plain scalar that a YAML 1.1 reader takes for something other than a string.
static NOT_A_STRING: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let alternatives = [
        // bool
        "yes|Yes|YES|no|No|NO|true|True|TRUE|false|False|FALSE|on|On|ON|off|Off|OFF",
        // float
        r"[-+]?(?:[0-9][0-9_]*)\.[0-9_]*(?:[eE][-+][0-9]+)?",
        r"\.[0-9][0-9_]*(?:[eE][-+][0-9]+)?",
        r"[-+]?[0-9][0-9_]*(?::[0-5]?[0-9])+\.[0-9_]*",
        r"[-+]?\.(?:inf|Inf|INF)",
        r"\.(?:nan|NaN|NAN)",
        // int
        "[-+]?0b[0-1_]+",
        "[-+]?0[0-7_]+",
        "[-+]?(?:0|[1-9][0-9_]*)",
        "[-+]?0x[0-9a-fA-F_]+",
        "[-+]?[1-9][0-9_]*(?::[0-5]?[0-9])+",
        // merge, null, value
        "<<",
        "~|null|Null|NULL",
        "=",
        // timestamp
        "[0-9]{4}-[0-9]{2}-[0-9]{2}",
        concat!(
            r"[0-9]{4}-[0-9][0-9]?-[0-9][0-9]?(?:[Tt]|[ \t]+)[0-9][0-9]?:[0-9]{2}:[0-9]{2}",
            r"(?:\.[0-9]*)?(?:[ \t]*(?:Z|[-+][0-9][0-9]?(?::[0-9]{2})?))?"
        ),
    ];
    Regex::new(&format!(r"^(?:{})\n?$", alternatives.join("|"))).ok()
});

const fn is_break(c: char) -> bool {
    matches!(c, '\n' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

const fn is_space_like(c: char) -> bool {
    matches!(c, '\0' | ' ' | '\t' | '\r') || is_break(c)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    Plain,
    Single,
    Double,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Empty,
    OneLine,
    Multiline,
}

/// What a string allows, as `analyze_scalar` decides it.
#[derive(Debug, Clone, Copy)]
struct Analysis {
    shape: Shape,
    plain: bool,
    single: bool,
}

fn analyze(text: &[char]) -> Analysis {
    if text.is_empty() {
        return Analysis {
            shape: Shape::Empty,
            plain: true,
            single: true,
        };
    }
    let mut indicators = text.starts_with(&['-', '-', '-']) || text.starts_with(&['.', '.', '.']);
    let (mut line_breaks, mut special) = (false, false);
    let (mut edge_space, mut break_space, mut space_break) = (false, false, false);
    let (mut previous_space, mut previous_break) = (false, false);
    for (index, &c) in text.iter().enumerate() {
        let before = index == 0 || text.get(index - 1).copied().is_some_and(is_space_like);
        let after = text.get(index + 1).copied().is_none_or(is_space_like);
        if index == 0 {
            indicators |=
                "#,[]{}&*!|>'\"%@`".contains(c) || (matches!(c, '?' | ':' | '-') && after);
        } else {
            indicators |= (c == ':' && after) || (c == '#' && before);
        }
        line_breaks |= is_break(c);
        if !(c == '\n' || (' '..='~').contains(&c)) {
            let printable = c == '\u{85}'
                || ('\u{a0}'..='\u{d7ff}').contains(&c)
                || ('\u{e000}'..='\u{fffd}').contains(&c)
                || ('\u{10000}'..'\u{10ffff}').contains(&c);
            special |= !printable || c == '\u{feff}';
        }
        let at_edge = index == 0 || index == text.len() - 1;
        if c == ' ' {
            edge_space |= at_edge;
            break_space |= previous_break;
        } else if is_break(c) {
            edge_space |= at_edge;
            space_break |= previous_space;
        }
        previous_space = c == ' ';
        previous_break = is_break(c);
    }
    let quoted_only = space_break || special;
    Analysis {
        shape: if line_breaks {
            Shape::Multiline
        } else {
            Shape::OneLine
        },
        plain: !(indicators || edge_space || break_space || quoted_only || line_breaks),
        single: !(break_space || quoted_only),
    }
}

/// A node's place, which decides how it is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Root,
    Item,
    Value,
    SimpleKey,
    ComplexKey,
}

struct Emitter {
    width: usize,
    out: String,
    column: usize,
    whitespace: bool,
    indention: bool,
    indent: Option<usize>,
}

impl Emitter {
    fn write(&mut self, text: impl IntoIterator<Item = char>) {
        for c in text {
            self.out.push(c);
            self.column += 1;
        }
    }

    fn indicator(&mut self, text: &str, need_space: bool, whitespace: bool, indention: bool) {
        if !self.whitespace && need_space {
            self.write([' ']);
        }
        self.whitespace = whitespace;
        self.indention = self.indention && indention;
        self.write(text.chars());
    }

    fn line_break(&mut self, c: char) {
        self.out.push(c);
        self.column = 0;
        self.whitespace = true;
        self.indention = true;
    }

    fn write_indent(&mut self) {
        let indent = self.indent.unwrap_or(0);
        if !self.indention || self.column > indent || (self.column == indent && !self.whitespace) {
            self.line_break('\n');
        }
        if self.column < indent {
            self.whitespace = true;
            self.write(std::iter::repeat_n(' ', indent - self.column));
        }
    }

    /// Returns the indent to restore.
    fn increase_indent(&mut self, flow: bool, indentless: bool) -> Option<usize> {
        let before = self.indent;
        self.indent = Some(match before {
            None => {
                if flow {
                    INDENT
                } else {
                    0
                }
            }
            Some(indent) if indentless => indent,
            Some(indent) => indent + INDENT,
        });
        before
    }

    fn node(&mut self, value: &Value, place: Place) {
        match value {
            Value::Object(map) if !map.is_empty() => {
                let before = self.increase_indent(false, false);
                for (key, item) in map {
                    self.write_indent();
                    let chars: Vec<char> = key.chars().collect();
                    let analysis = analyze(&chars);
                    if chars.len() < SIMPLE_KEY && analysis.shape == Shape::OneLine {
                        self.string(key, Place::SimpleKey);
                        self.indicator(":", false, false, false);
                    } else {
                        self.indicator("?", true, false, true);
                        self.string(key, Place::ComplexKey);
                        self.write_indent();
                        self.indicator(":", true, false, true);
                    }
                    self.node(item, Place::Value);
                }
                self.indent = before;
            }
            Value::Array(items) if !items.is_empty() => {
                // A list that is a mapping's value is not indented under its key.
                let in_mapping = matches!(place, Place::Value | Place::ComplexKey);
                let before = self.increase_indent(false, in_mapping && !self.indention);
                for item in items {
                    self.write_indent();
                    self.indicator("-", true, false, true);
                    self.node(item, Place::Item);
                }
                self.indent = before;
            }
            Value::Object(_) => self.empty("{", "}"),
            Value::Array(_) => self.empty("[", "]"),
            Value::String(text) => self.string(text, place),
            Value::Null => self.literal("null"),
            Value::Bool(flag) => self.literal(if *flag { "true" } else { "false" }),
            Value::Number(number) => {
                let text = match number.as_f64() {
                    Some(float) if number.is_f64() => {
                        let mut text = py_float(float);
                        if !text.contains('.') {
                            text = text.replacen('e', ".0e", 1);
                        }
                        text
                    }
                    _ => number.to_string(),
                };
                self.literal(&text);
            }
        }
    }

    fn empty(&mut self, open: &str, close: &str) {
        self.indicator(open, true, true, false);
        self.indicator(close, false, false, false);
    }

    /// A number, boolean or null: always plain.
    fn literal(&mut self, text: &str) {
        let before = self.increase_indent(true, false);
        let chars: Vec<char> = text.chars().collect();
        self.plain(&chars, true);
        self.indent = before;
    }

    fn string(&mut self, text: &str, place: Place) {
        let chars: Vec<char> = text.chars().collect();
        let analysis = analyze(&chars);
        let key = place == Place::SimpleKey;
        let reads_as_string =
            !text.is_empty() && !NOT_A_STRING.as_ref().is_some_and(|r| r.is_match(text));
        let multiline_key = key && analysis.shape == Shape::Multiline;
        let style = if reads_as_string && analysis.plain && !multiline_key {
            Style::Plain
        } else if analysis.single && !multiline_key {
            Style::Single
        } else {
            Style::Double
        };
        let before = self.increase_indent(true, false);
        match style {
            Style::Plain => self.plain(&chars, !key),
            Style::Single => self.single_quoted(&chars, !key),
            Style::Double => self.double_quoted(&chars, !key),
        }
        self.indent = before;
    }

    fn plain(&mut self, text: &[char], split: bool) {
        if !self.whitespace {
            self.write([' ']);
        }
        self.whitespace = false;
        self.indention = false;
        let mut spaces = false;
        let mut start = 0;
        for end in 0..=text.len() {
            let c = text.get(end).copied();
            if spaces {
                if c != Some(' ') {
                    if start + 1 == end && self.column > self.width && split {
                        self.write_indent();
                        self.whitespace = false;
                        self.indention = false;
                    } else {
                        self.write(text[start..end].iter().copied());
                    }
                    start = end;
                }
            } else if c.is_none_or(|c| c == ' ') {
                self.write(text[start..end].iter().copied());
                start = end;
            }
            spaces = c == Some(' ');
        }
    }

    fn single_quoted(&mut self, text: &[char], split: bool) {
        self.indicator("'", true, false, false);
        let (mut spaces, mut breaks) = (false, false);
        let mut start = 0;
        for end in 0..=text.len() {
            let c = text.get(end).copied();
            if spaces {
                if c != Some(' ') {
                    let fold = start + 1 == end
                        && self.column > self.width
                        && split
                        && start != 0
                        && end != text.len();
                    if fold {
                        self.write_indent();
                    } else {
                        self.write(text[start..end].iter().copied());
                    }
                    start = end;
                }
            } else if breaks {
                if !c.is_some_and(is_break) {
                    if text.get(start) == Some(&'\n') {
                        self.line_break('\n');
                    }
                    for &br in &text[start..end] {
                        self.line_break(br);
                    }
                    self.write_indent();
                    start = end;
                }
            } else if c.is_none_or(|c| c == ' ' || c == '\'' || is_break(c)) && start < end {
                self.write(text[start..end].iter().copied());
                start = end;
            }
            if c == Some('\'') {
                self.write(['\'', '\'']);
                start = end + 1;
            }
            if let Some(c) = c {
                spaces = c == ' ';
                breaks = is_break(c);
            }
        }
        self.indicator("'", false, false, false);
    }

    fn double_quoted(&mut self, text: &[char], split: bool) {
        self.indicator("\"", true, false, false);
        let mut start = 0;
        for end in 0..=text.len() {
            let c = text.get(end).copied();
            let as_is = c.is_some_and(|c| {
                !matches!(c, '"' | '\\' | '\u{feff}')
                    && !is_break(c)
                    && ((' '..='~').contains(&c)
                        || ('\u{a0}'..='\u{d7ff}').contains(&c)
                        || ('\u{e000}'..='\u{fffd}').contains(&c))
            });
            if !as_is {
                if start < end {
                    self.write(text[start..end].iter().copied());
                    start = end;
                }
                if let Some(c) = c {
                    self.write(escape(c).chars());
                    start = end + 1;
                }
            }
            // `start` is past `end` right after an escape.
            let pending = (self.column + end).saturating_sub(start);
            if end > 0
                && end + 1 < text.len()
                && (c == Some(' ') || start >= end)
                && pending > self.width
                && split
            {
                if start < end {
                    self.write(text[start..end].iter().copied());
                    start = end;
                }
                self.write(['\\']);
                self.write_indent();
                self.whitespace = false;
                self.indention = false;
                if text.get(start) == Some(&' ') {
                    self.write(['\\']);
                }
            }
        }
        self.indicator("\"", false, false, false);
    }
}

fn escape(c: char) -> String {
    let short = match c {
        '\0' => "0",
        '\u{7}' => "a",
        '\u{8}' => "b",
        '\t' => "t",
        '\n' => "n",
        '\u{b}' => "v",
        '\u{c}' => "f",
        '\r' => "r",
        '\u{1b}' => "e",
        '"' => "\"",
        '\\' => "\\",
        '\u{85}' => "N",
        '\u{a0}' => "_",
        '\u{2028}' => "L",
        '\u{2029}' => "P",
        _ => "",
    };
    if !short.is_empty() {
        return format!("\\{short}");
    }
    let code = u32::from(c);
    let mut out = String::new();
    // Writing to a String cannot fail.
    let _ = match code {
        0..=0xff => write!(out, "\\x{code:02X}"),
        0x100..=0xffff => write!(out, "\\u{code:04X}"),
        _ => write!(out, "\\U{code:08X}"),
    };
    out
}

/// The document for a mapping or a list, ending in a newline.
#[must_use]
pub fn safe_dump(value: &Value) -> String {
    safe_dump_width(value, WIDTH)
}

/// [`safe_dump`] with another `width=` (`brandforge dev` writes with 110).
#[must_use]
pub fn safe_dump_width(value: &Value, width: usize) -> String {
    let mut emitter = Emitter {
        width,
        out: String::new(),
        column: 0,
        whitespace: true,
        indention: true,
        indent: None,
    };
    emitter.node(value, Place::Root);
    emitter.indent = None;
    emitter.write_indent();
    emitter.out
}
