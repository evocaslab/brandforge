//! Words a JSON Schema failure exactly as the Python tool does (`schema.py` over `jsonschema` 4.26).
//!
//! The Rust `jsonschema` crate words its errors its own way (`"white" does not match "^#..."`); a kit's problem lines
//! must be the same bytes in both implementations, so this module rebuilds each message from the error's kind and
//! instance: values are shown with Python's `repr`, the text is `jsonschema`'s, the path is the instance path with
//! dots, and an `anyOf` shows the deepest branch that is not "must be null" (as `_describe` in `schema.py`).
//!
//! Keywords handled: every keyword the two shipped schemas use (`type`, `required`, `additionalProperties`, `enum`,
//! `const`, `pattern`, `minLength`, `maxLength`, `minItems`, `maxItems`, `uniqueItems`, `minProperties`,
//! `propertyNames`, `minimum`, `maximum`, `exclusiveMinimum`, `anyOf`); [`HANDLED`] lists them and a test fails when a
//! schema gains another. A kind outside that set keeps the crate's own wording (never reached with the shipped schemas).

use jsonschema::ValidationError;
use jsonschema::error::{TypeKind, ValidationErrorKind};
use serde_json::Value;

/// Schema keywords whose failure messages match Python's byte for byte; `$ref` and the annotations add no message.
pub const HANDLED: [&str; 17] = [
    "type",
    "required",
    "additionalProperties",
    "enum",
    "const",
    "pattern",
    "minLength",
    "maxLength",
    "minItems",
    "maxItems",
    "uniqueItems",
    "minProperties",
    "propertyNames",
    "minimum",
    "maximum",
    "exclusiveMinimum",
    "anyOf",
];

/// Python's `str.isprintable` for one character, as far as std knows: controls, separators and the format,
/// private-use and non-character code points are not printable. (Unassigned code points are not detected.)
fn printable(c: char) -> bool {
    let code = u32::from(c);
    if c == ' ' {
        return true;
    }
    if c.is_control() || c.is_whitespace() {
        return false;
    }
    let format = matches!(code, 0xAD | 0x600..=0x605 | 0x61C | 0x6DD | 0x70F | 0x8E2 | 0x180E
        | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x2064 | 0x2066..=0x206F | 0xFEFF
        | 0xFFF9..=0xFFFB | 0x110BD | 0x1D173..=0x1D17A | 0xE0001 | 0xE0020..=0xE007F);
    let private = matches!(code, 0xE000..=0xF8FF | 0xF0000..=0xFFFFD | 0x10_0000..=0x10_FFFD);
    let non_character = (code & 0xFFFE) == 0xFFFE || matches!(code, 0xFDD0..=0xFDEF);
    !(format || private || non_character)
}

/// Python's `repr` of a string: single quotes unless the text holds `'` and no `"`.
fn repr_str(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::with_capacity(text.len() + 2);
    out.push(quote);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if printable(c) => out.push(c),
            c => {
                let code = u32::from(c);
                let escaped = if code < 0x100 {
                    format!("\\x{code:02x}")
                } else if code < 0x1_0000 {
                    format!("\\u{code:04x}")
                } else {
                    format!("\\U{code:08x}")
                };
                out.push_str(&escaped);
            }
        }
    }
    out.push(quote);
    out
}

/// Python's `repr` of a float: the shortest digits that read back the same, fixed notation for exponents from -4 to 15.
fn repr_float(number: f64) -> String {
    if number.is_nan() {
        return "nan".to_owned();
    }
    if number.is_infinite() {
        return if number < 0.0 { "-inf" } else { "inf" }.to_owned();
    }
    let sign = if number.is_sign_negative() { "-" } else { "" };
    // `{:e}` gives the shortest round-trip digits as `d.ddde<exp>`.
    let scientific = format!("{:e}", number.abs());
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let point = exponent + 1; // digits before the decimal point
    let body = if (-3..=16).contains(&point) {
        if point <= 0 {
            format!(
                "0.{}{digits}",
                "0".repeat(usize::try_from(-point).unwrap_or(0))
            )
        } else {
            let point = usize::try_from(point).unwrap_or(0);
            if digits.len() <= point {
                format!("{digits}{}.0", "0".repeat(point - digits.len()))
            } else {
                format!("{}.{}", &digits[..point], &digits[point..])
            }
        }
    } else {
        let (head, tail) = digits.split_at(1);
        let fraction = if tail.is_empty() {
            String::new()
        } else {
            format!(".{tail}")
        };
        let sign_exp = if exponent < 0 { '-' } else { '+' };
        format!("{head}{fraction}e{sign_exp}{:02}", exponent.abs())
    };
    format!("{sign}{body}")
}

/// Python's `repr` of a parsed JSON or YAML value.
#[must_use]
pub fn repr(value: &Value) -> String {
    match value {
        Value::Null => "None".to_owned(),
        Value::Bool(true) => "True".to_owned(),
        Value::Bool(false) => "False".to_owned(),
        Value::Number(number) => {
            if number.is_f64() {
                number
                    .as_f64()
                    .map_or_else(|| number.to_string(), repr_float)
            } else {
                number.to_string()
            }
        }
        Value::String(text) => repr_str(text),
        Value::Array(items) => format!(
            "[{}]",
            items.iter().map(repr).collect::<Vec<_>>().join(", ")
        ),
        Value::Object(map) => format!(
            "{{{}}}",
            map.iter()
                .map(|(key, item)| format!("{}: {}", repr_str(key), repr(item)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// `jsonschema`: "should be non-empty" for a minimum of 1.
fn too_short(limit: u64) -> &'static str {
    if limit == 1 {
        "should be non-empty"
    } else {
        "is too short"
    }
}

/// `jsonschema`: "is expected to be empty" for a maximum of 0.
fn too_long(limit: u64) -> &'static str {
    if limit == 0 {
        "is expected to be empty"
    } else {
        "is too long"
    }
}

fn type_name(kind: &TypeKind) -> String {
    match kind {
        TypeKind::Single(single) => repr_str(&single.to_string()),
        TypeKind::Multiple(set) => set
            .iter()
            .map(|one| repr_str(&one.to_string()))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

/// The message `jsonschema` (Python) gives this error, with `Python`'s `repr` of the values.
fn message(error: &ValidationError<'_>) -> String {
    let instance = error.instance();
    let shown = repr(instance);
    match error.kind() {
        ValidationErrorKind::Type { kind } => format!("{shown} is not of type {}", type_name(kind)),
        ValidationErrorKind::Required { property } => {
            format!("{} is a required property", repr(property))
        }
        ValidationErrorKind::AdditionalProperties { unexpected } => {
            let mut names = unexpected.clone();
            names.sort();
            let verb = if names.len() == 1 { "was" } else { "were" };
            let joined = names
                .iter()
                .map(|name| repr_str(name))
                .collect::<Vec<_>>()
                .join(", ");
            format!("Additional properties are not allowed ({joined} {verb} unexpected)")
        }
        ValidationErrorKind::Enum { options } => format!("{shown} is not one of {}", repr(options)),
        ValidationErrorKind::Constant { expected_value } => {
            format!("{} was expected", repr(expected_value))
        }
        ValidationErrorKind::Pattern { pattern } => {
            format!("{shown} does not match {}", repr_str(pattern))
        }
        ValidationErrorKind::MinLength { limit } | ValidationErrorKind::MinItems { limit } => {
            format!("{shown} {}", too_short(*limit))
        }
        ValidationErrorKind::MaxLength { limit } | ValidationErrorKind::MaxItems { limit } => {
            format!("{shown} {}", too_long(*limit))
        }
        ValidationErrorKind::UniqueItems => format!("{shown} has non-unique elements"),
        ValidationErrorKind::MinProperties { limit } => {
            let text = if *limit == 1 {
                "should be non-empty"
            } else {
                "does not have enough properties"
            };
            format!("{shown} {text}")
        }
        ValidationErrorKind::Minimum { limit } => {
            format!("{shown} is less than the minimum of {}", repr(limit))
        }
        ValidationErrorKind::Maximum { limit } => {
            format!("{shown} is greater than the maximum of {}", repr(limit))
        }
        ValidationErrorKind::ExclusiveMinimum { limit } => {
            format!(
                "{shown} is less than or equal to the minimum of {}",
                repr(limit)
            )
        }
        ValidationErrorKind::ExclusiveMaximum { limit } => {
            format!(
                "{shown} is greater than or equal to the maximum of {}",
                repr(limit)
            )
        }
        ValidationErrorKind::AnyOf { .. } => {
            format!("{shown} is not valid under any of the given schemas")
        }
        _ => error.to_string(),
    }
}

/// The error a problem line names: for an `anyOf`, the deepest branch error that is not "must be null" (the first
/// of equally deep ones), else the error itself; a `propertyNames` failure is its inner error at the object's path.
fn shown<'a>(error: &'a ValidationError<'static>, schema: &Value) -> &'a ValidationError<'static> {
    let chosen = pick(error, schema);
    match chosen.kind() {
        ValidationErrorKind::PropertyNames { error: inner } => inner,
        _ => chosen,
    }
}

fn pick<'a>(error: &'a ValidationError<'static>, schema: &Value) -> &'a ValidationError<'static> {
    match error.kind() {
        ValidationErrorKind::AnyOf { context } => {
            let all: Vec<&ValidationError<'static>> = context.iter().flatten().collect();
            let not_null: Vec<&ValidationError<'static>> = all
                .iter()
                .copied()
                .filter(|branch| !is_null_type(branch))
                .collect();
            let mut pool = if not_null.is_empty() { all } else { not_null };
            // Python lists the branch errors in the order it visits the schema; the first deepest one is shown.
            pool.sort_by_cached_key(|branch| visit_order(branch, schema));
            let mut best: Option<&ValidationError<'static>> = None;
            for branch in pool {
                if best.is_none_or(|current| depth(branch) > depth(current)) {
                    best = Some(branch);
                }
            }
            best.unwrap_or(error)
        }
        _ => error,
    }
}

/// Where Python's depth-first walk of the schema reaches this error: at each step the position of the keyword (or
/// property) among its siblings in the schema file, and, below `items`, the index of the array element.
/// (`additionalProperties` ties follow a Python `set`, whose order is arbitrary; they get the file's key order.)
fn visit_order(error: &ValidationError<'_>, schema: &Value) -> Vec<usize> {
    let evaluation = error.evaluation_path().to_string();
    let instance = error.instance_path().to_string();
    let mut elements = instance.split('/').skip(1);
    let mut key = Vec::new();
    let mut node = schema;
    let mut segments = evaluation.split('/').skip(1);
    while let Some(raw) = segments.next() {
        let segment = raw.replace("~1", "/").replace("~0", "~");
        match node {
            Value::Object(map) => {
                if segment == "$ref" {
                    let target = map
                        .get("$ref")
                        .and_then(Value::as_str)
                        .and_then(|reference| schema.pointer(reference.trim_start_matches('#')));
                    node = target.unwrap_or(node);
                    continue;
                }
                key.push(
                    map.keys()
                        .position(|name| *name == segment)
                        .unwrap_or(usize::MAX),
                );
                node = map.get(&segment).unwrap_or(node);
                match segment.as_str() {
                    "properties" => {
                        let _ = elements.next();
                        if let Some(name) = segments.next() {
                            let name = name.replace("~1", "/").replace("~0", "~");
                            key.push(
                                node.as_object()
                                    .and_then(|properties| {
                                        properties.keys().position(|each| *each == name)
                                    })
                                    .unwrap_or(usize::MAX),
                            );
                            node = node.get(&name).unwrap_or(node);
                        }
                    }
                    "items" => {
                        let index = elements.next().and_then(|text| text.parse().ok());
                        key.push(index.unwrap_or(usize::MAX));
                    }
                    "additionalProperties" => {
                        let _ = elements.next();
                    }
                    _ => {}
                }
            }
            Value::Array(list) => {
                let index: usize = segment.parse().unwrap_or(usize::MAX);
                key.push(index);
                node = list.get(index).unwrap_or(node);
            }
            _ => break,
        }
    }
    key
}

fn is_null_type(error: &ValidationError<'_>) -> bool {
    matches!(
        error.kind(),
        ValidationErrorKind::Type { kind: TypeKind::Single(single) } if single.to_string() == "null"
    )
}

fn depth(error: &ValidationError<'_>) -> usize {
    error.instance_path().into_iter().count()
}

/// One problem line: `path: message (schema FILE #/schema/path)`, `where` being `fallback` for the document itself.
#[must_use]
pub fn problem_line(
    error: &ValidationError<'static>,
    schema: &Value,
    file: &str,
    fallback: &str,
) -> String {
    let error = shown(error, schema);
    let place = error.instance_path().to_string();
    let place = place
        .split('/')
        .skip(1)
        .map(unescape)
        .collect::<Vec<_>>()
        .join(".");
    let place = if place.is_empty() { fallback } else { &place };
    format!(
        "{place}: {} (schema {file} #{})",
        message(error),
        schema_path(error)
    )
}

/// The path of the keyword through the schema as `jsonschema` (Python) reports it: the `evaluation path`, where a
/// `$ref` is followed but adds no segment.
fn schema_path(error: &ValidationError<'_>) -> String {
    let path = error.evaluation_path().to_string();
    let kept: Vec<&str> = path
        .split('/')
        .skip(1)
        .filter(|segment| *segment != "$ref")
        .collect();
    let joined = kept
        .iter()
        .map(|segment| unescape(segment))
        .collect::<Vec<_>>()
        .join("/");
    format!("/{joined}")
}

/// One JSON pointer segment as the key it stands for.
fn unescape(segment: &str) -> String {
    segment.replace("~1", "/").replace("~0", "~")
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "test code")]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn strings_use_pythons_quotes_and_escapes() {
        assert_eq!(repr_str("white"), "'white'");
        assert_eq!(repr_str("it's"), "\"it's\"");
        assert_eq!(repr_str("it's \"x\""), "'it\\'s \"x\"'");
        assert_eq!(repr_str("a\nb\tc\\d"), "'a\\nb\\tc\\\\d'");
        assert_eq!(
            repr_str("\u{e9}\u{4e2d}\u{1f600}"),
            "'\u{e9}\u{4e2d}\u{1f600}'"
        );
        assert_eq!(
            repr_str("\u{0}\u{7f}\u{200b}\u{e000}"),
            "'\\x00\\x7f\\u200b\\ue000'"
        );
    }

    #[test]
    fn floats_use_pythons_repr() {
        let cases = [
            (1.5, "1.5"),
            (1.0, "1.0"),
            (0.0, "0.0"),
            (-2.25, "-2.25"),
            (0.0001, "0.0001"),
            (0.00001, "1e-05"),
            (1e15, "1000000000000000.0"),
            (1e16, "1e+16"),
            (1.5e20, "1.5e+20"),
            (123_456_789.125, "123456789.125"),
            (0.1, "0.1"),
        ];
        for (number, expected) in cases {
            assert_eq!(repr_float(number), expected, "{number}");
        }
    }

    /// Every keyword the shipped schemas use that can fail is one this module words; a new one needs a new arm.
    #[test]
    fn schemas_use_only_handled_keywords() {
        const SILENT: [&str; 21] = [
            "$schema",
            "$id",
            "$defs",
            "$ref",
            "title",
            "description",
            "default",
            "properties",
            "items",
            "examples",
            "maxLength",
            "minLength",
            "pattern",
            "type",
            "enum",
            "const",
            "required",
            "minimum",
            "maximum",
            "uniqueItems",
            "exclusiveMinimum",
        ];
        fn walk(node: &Value, keywords: &mut Vec<String>, in_properties: bool) {
            match node {
                Value::Object(map) => {
                    for (key, value) in map {
                        if !in_properties {
                            keywords.push(key.clone());
                        }
                        if !matches!(key.as_str(), "default" | "enum" | "const" | "examples") {
                            walk(value, keywords, key == "properties" || key == "$defs");
                        }
                    }
                }
                Value::Array(list) => list.iter().for_each(|item| walk(item, keywords, false)),
                _ => {}
            }
        }
        for text in [
            include_str!("../assets/brand.schema.json"),
            include_str!("../assets/brand.schema-2.json"),
            include_str!("../assets/brand.schema-light.json"),
        ] {
            let schema: Value = serde_json::from_str(text).unwrap();
            let mut keywords = Vec::new();
            walk(&schema, &mut keywords, false);
            for keyword in keywords {
                let known =
                    HANDLED.contains(&keyword.as_str()) || SILENT.contains(&keyword.as_str());
                assert!(
                    known,
                    "schema keyword {keyword} has no Python-worded message"
                );
            }
        }
    }

    #[test]
    fn a_key_with_a_slash_or_tilde_is_named_as_written() {
        let schema = json!({"properties": {"a/b~c": {"type": "string"}}});
        let validator = jsonschema::validator_for(&schema).unwrap();
        let document = json!({"a/b~c": 1});
        let line = validator
            .iter_errors(&document)
            .map(|error| problem_line(&error.to_owned(), &schema, "s.json", "x"))
            .next()
            .unwrap();
        assert!(line.starts_with("a/b~c: "), "{line}");
    }

    #[test]
    fn containers_use_pythons_repr() {
        let value = json!({"a": [true, null, 1, 2.5, "x"], "b": {}});
        assert_eq!(repr(&value), "{'a': [True, None, 1, 2.5, 'x'], 'b': {}}");
    }
}
