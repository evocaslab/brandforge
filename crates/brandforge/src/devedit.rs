//! `brandforge dev ...`: edit the `development:` block of brand.yaml in one command.
//!
//! Port of `src/brandforge/devedit.py`. Only the `development:` block is rewritten (key order stays as written, new
//! entries go last), the rest of the file is kept byte for byte, comments included. The result is validated as a whole
//! before anything is written. The block is written as `yaml.safe_dump(..., width=110)` does ([`crate::pyyaml`]).
//!
//! Known gaps against Python: the block is read as YAML 1.2 (so `yes` stays a string, where `PyYAML` reads a boolean),
//! and a block with no `items:` list stops with a message where Python stops with a traceback.

use std::fmt;
use std::fs;
use std::path::Path;

use serde_json::{Map, Value};

use crate::load::{BRAND_FILE, parse_brand};
use crate::pyyaml::safe_dump_width;
use crate::text::{py_repr, py_space, strip};

const BLOCK: &str = "development:";
const KEY: &str = "development";
const WIDTH: usize = 110;

/// The edit is not possible or would make brand.yaml invalid; nothing was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevEditError(pub String);

impl fmt::Display for DevEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DevEditError {}

fn fail<T>(message: impl Into<String>) -> Result<T, DevEditError> {
    Err(DevEditError(message.into()))
}

/// Today's date in the local zone, `YYYY-MM-DD`.
#[must_use]
pub fn today() -> String {
    jiff::ZonedDateTime::now().date().to_string()
}

/// Python's `when or _today()`: an empty `--date` also means today.
fn date_or_today(when: Option<&str>) -> String {
    when.filter(|w| !w.is_empty())
        .map_or_else(today, str::to_owned)
}

/// `str.splitlines(keepends=True)`.
fn split_lines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((index, c)) = chars.next() {
        let breaks = matches!(
            c,
            '\n' | '\r'
                | '\u{b}'
                | '\u{c}'
                | '\u{1c}'
                | '\u{1d}'
                | '\u{1e}'
                | '\u{85}'
                | '\u{2028}'
                | '\u{2029}'
        );
        if !breaks {
            continue;
        }
        let mut end = index + c.len_utf8();
        if c == '\r' && chars.peek().is_some_and(|&(_, next)| next == '\n') {
            end += 1;
            chars.next();
        }
        lines.push(&text[start..end]);
        start = end;
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}

/// `re.match(r"^[^\s#-]", line)`.
fn is_top_key(line: &str) -> bool {
    line.chars()
        .next()
        .is_some_and(|c| !py_space(c) && c != '#' && c != '-')
}

/// Text before the `development:` block, the block, and what follows (leading comments stay with the next key).
fn split(text: &str) -> (String, String, String) {
    let lines = split_lines(text);
    let Some(start) = lines.iter().position(|line| line.starts_with(BLOCK)) else {
        return (text.to_owned(), String::new(), String::new());
    };
    let mut end = (start + 1..lines.len())
        .find(|&i| is_top_key(lines[i]))
        .unwrap_or(lines.len());
    while end - 1 > start && (strip(lines[end - 1]).is_empty() || lines[end - 1].starts_with('#')) {
        end -= 1;
    }
    (
        lines[..start].concat(),
        lines[start..end].concat(),
        lines[end..].concat(),
    )
}

fn block_data(block: &str) -> Result<Value, DevEditError> {
    if block.is_empty() {
        let mut data = Map::new();
        data.insert("items".to_owned(), Value::Array(Vec::new()));
        return Ok(Value::Object(data));
    }
    let loaded: Value = serde_saphyr::from_str(block)
        .map_err(|error| DevEditError(format!("development: not valid YAML: {error}")))?;
    match loaded {
        Value::Object(mut map) => match map.remove(KEY) {
            Some(data @ Value::Object(_)) => Ok(data),
            _ => fail("development: must be a mapping"),
        },
        _ => fail("development: must be a mapping"),
    }
}

fn items_of(data: &mut Value) -> Result<&mut Vec<Value>, DevEditError> {
    match data.get_mut("items") {
        Some(Value::Array(items)) => Ok(items),
        _ => fail("development: needs an `items:` list"),
    }
}

fn id_of(item: &Value) -> Option<&str> {
    item.get("id").and_then(Value::as_str)
}

fn shown(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => "None".to_owned(),
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
    }
}

fn item_mut<'a>(data: &'a mut Value, item_id: &str) -> Result<&'a mut Value, DevEditError> {
    let items = items_of(data)?;
    let Some(index) = items.iter().position(|i| id_of(i) == Some(item_id)) else {
        let known: Vec<String> = items.iter().map(|i| shown(i.get("id"))).collect();
        let known = if known.is_empty() {
            "none".to_owned()
        } else {
            known.join(", ")
        };
        return fail(format!(
            "no development item {} (known: {known}); add it with `brandforge dev add-item`",
            py_repr(item_id)
        ));
    };
    Ok(&mut items[index])
}

/// `item.setdefault(key, [])` as a list.
fn list_of<'a>(item: &'a mut Value, key: &str) -> Result<&'a mut Vec<Value>, DevEditError> {
    let Value::Object(map) = item else {
        return fail("development: an item must be a mapping");
    };
    match map
        .entry(key.to_owned())
        .or_insert_with(|| Value::Array(Vec::new()))
    {
        Value::Array(list) => Ok(list),
        _ => fail(format!("development: `{key}` must be a list")),
    }
}

fn object(entries: Vec<(&str, Value)>) -> Value {
    Value::Object(
        entries
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    )
}

fn text(value: &str) -> Value {
    Value::String(value.to_owned())
}

/// Apply `change` to the block's data, validate the whole file, then write it (only when it differs).
fn edit(
    kit: &Path,
    change: impl FnOnce(&mut Value) -> Result<(), DevEditError>,
) -> Result<(), DevEditError> {
    let path = kit.join(BRAND_FILE);
    let original = fs::read_to_string(&path)
        .map_err(|error| DevEditError(format!("{}: {error}", path.display())))?;
    let (mut before, block, after) = split(&original);
    let mut data = block_data(&block)?;
    change(&mut data)?;
    if !before.ends_with("\n\n") && !before.is_empty() {
        before = format!("{}\n\n", before.trim_end_matches('\n'));
    }
    let mut wrapper = Map::new();
    wrapper.insert(KEY.to_owned(), data);
    let mut new_text = before + &safe_dump_width(&Value::Object(wrapper), WIDTH);
    if !after.is_empty() {
        new_text.push('\n');
        new_text.push_str(after.trim_start_matches('\n'));
    }
    parse_brand(&new_text, Some(&path)).map_err(|error| DevEditError(error.problems.join("; ")))?;
    if new_text != original {
        crate::safe_write::write(&path, new_text)
            .map_err(|error| DevEditError(format!("{}: {error}", path.display())))?;
    }
    Ok(())
}

/// `dev add-item`.
///
/// # Errors
///
/// [`DevEditError`] when the id exists, the file cannot be written, or the result would be invalid.
pub fn add_item(
    kit: &Path,
    item_id: &str,
    kind: &str,
    title: &str,
    status: &str,
    codes: &[String],
) -> Result<(), DevEditError> {
    edit(kit, |data| {
        let items = items_of(data)?;
        if items.iter().any(|i| id_of(i) == Some(item_id)) {
            return fail(format!(
                "development item {} already exists",
                py_repr(item_id)
            ));
        }
        let titles: Map<String, Value> = codes
            .iter()
            .map(|code| (code.clone(), text(title)))
            .collect();
        items.push(object(vec![
            ("id", text(item_id)),
            ("title", Value::Object(titles)),
            ("kind", text(kind)),
            ("status", text(status)),
            ("variants", Value::Array(Vec::new())),
            ("comments", Value::Array(Vec::new())),
        ]));
        Ok(())
    })
}

/// What a variant is made of: the key (`path`, `colours` or `text`) and its value.
pub struct Source {
    pub key: &'static str,
    pub value: Value,
}

/// The fields of a new variant.
pub struct Variant<'a> {
    pub id: &'a str,
    pub label: &'a str,
    pub author: &'a str,
    pub source: Source,
    pub when: Option<&'a str>,
    pub pick: bool,
}

/// `dev add-variant`.
///
/// # Errors
///
/// [`DevEditError`] when the item is unknown, the variant exists, or the result would be invalid.
pub fn add_variant(kit: &Path, item_id: &str, variant: Variant<'_>) -> Result<(), DevEditError> {
    edit(kit, |data| {
        let item = item_mut(data, item_id)?;
        let variants = list_of(item, "variants")?;
        if variants.iter().any(|v| id_of(v) == Some(variant.id)) {
            return fail(format!(
                "variant {} already exists in {}",
                py_repr(variant.id),
                py_repr(item_id)
            ));
        }
        let date = date_or_today(variant.when);
        variants.push(object(vec![
            ("id", text(variant.id)),
            ("label", text(variant.label)),
            ("author", text(variant.author)),
            ("date", Value::String(date)),
            (variant.source.key, variant.source.value),
        ]));
        if variant.pick
            && let Value::Object(map) = item
        {
            map.insert("pick".to_owned(), text(variant.id));
        }
        Ok(())
    })
}

/// The variants `dev sketch` made, to be recorded in one edit.
pub struct Sketch<'a> {
    pub item_id: &'a str,
    /// The title and language codes of the item, used only when it does not exist yet.
    pub title: &'a str,
    pub codes: &'a [String],
    pub author: &'a str,
    pub when: Option<&'a str>,
    /// (variant id, label, kit-relative path).
    pub variants: &'a [(&'a str, &'a str, String)],
}

/// `dev sketch`: the item (a `mark` in `exploring`, when new) and one `path` variant per candidate. A variant that
/// already names the same path stays as it is, so a second run changes nothing.
///
/// # Errors
///
/// [`DevEditError`] when a variant id is taken by something else, or the result would be invalid.
pub fn add_sketch(kit: &Path, sketch: &Sketch<'_>) -> Result<(), DevEditError> {
    edit(kit, |data| {
        let items = items_of(data)?;
        if !items.iter().any(|i| id_of(i) == Some(sketch.item_id)) {
            let titles: Map<String, Value> = sketch
                .codes
                .iter()
                .map(|code| (code.clone(), text(sketch.title)))
                .collect();
            items.push(object(vec![
                ("id", text(sketch.item_id)),
                ("title", Value::Object(titles)),
                ("kind", text("mark")),
                ("status", text("exploring")),
                ("variants", Value::Array(Vec::new())),
                ("comments", Value::Array(Vec::new())),
            ]));
        }
        let variants = list_of(item_mut(data, sketch.item_id)?, "variants")?;
        for (id, label, path) in sketch.variants {
            match variants.iter().find(|v| id_of(v) == Some(id)) {
                Some(have) if have.get("path").and_then(Value::as_str) == Some(path) => {}
                Some(_) if variants.is_empty() => {
                    return fail(format!(
                        "variant {} already exists in {}",
                        py_repr(id),
                        py_repr(sketch.item_id)
                    ));
                }
                Some(_) => {}
                None => variants.push(object(vec![
                    ("id", text(id)),
                    ("label", text(label)),
                    ("author", text(sketch.author)),
                    ("date", Value::String(date_or_today(sketch.when))),
                    ("path", text(path)),
                ])),
            }
        }
        Ok(())
    })
}

/// The number in a `c<number>` id.
fn comment_number(id: &str) -> Option<usize> {
    let digits = id.strip_prefix('c')?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// The fields of a new comment.
pub struct Comment<'a> {
    pub author: &'a str,
    pub text: &'a str,
    pub reply_to: Option<&'a str>,
    pub when: Option<&'a str>,
}

/// `dev comment`: append a comment; returns its generated id (`c1`, `c2`, ...).
///
/// # Errors
///
/// [`DevEditError`] when the item is unknown or the result would be invalid.
pub fn add_comment(
    kit: &Path,
    item_id: &str,
    comment: &Comment<'_>,
) -> Result<String, DevEditError> {
    let mut made = String::new();
    edit(kit, |data| {
        let item = item_mut(data, item_id)?;
        let comments = list_of(item, "comments")?;
        let highest = comments
            .iter()
            .filter_map(|c| comment_number(id_of(c).unwrap_or("")))
            .max();
        made = format!("c{}", highest.unwrap_or(comments.len()) + 1);
        let date = date_or_today(comment.when);
        let mut entry = vec![
            ("id", text(&made)),
            ("author", text(comment.author)),
            ("date", Value::String(date)),
            ("text", text(comment.text)),
        ];
        // Python tests the truthiness: an empty `--reply-to` adds nothing.
        if let Some(reply_to) = comment.reply_to.filter(|r| !r.is_empty()) {
            entry.push(("reply_to", text(reply_to)));
        }
        comments.push(object(entry));
        Ok(())
    })?;
    Ok(made)
}

/// `dev set-status`.
///
/// # Errors
///
/// [`DevEditError`] when the item is unknown or the result would be invalid.
pub fn set_status(
    kit: &Path,
    item_id: &str,
    status: &str,
    became: Option<&str>,
) -> Result<(), DevEditError> {
    edit(kit, |data| {
        let item = item_mut(data, item_id)?;
        let Value::Object(map) = item else {
            return fail("development: an item must be a mapping");
        };
        map.insert("status".to_owned(), text(status));
        if status == "chosen" {
            if let Some(became) = became {
                map.insert("became".to_owned(), text(became));
            }
        } else {
            map.shift_remove("became");
        }
        Ok(())
    })
}
