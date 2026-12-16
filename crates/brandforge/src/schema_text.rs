//! Schema problems worded as Python's `jsonschema` does (`src/brandforge/schema.py` `_describe`): values shown with
//! Python's `repr`, and the schema path without the `$ref` steps the crate keeps in its evaluation path.

use jsonschema::ValidationError;
use jsonschema::error::{TypeKind, ValidationErrorKind};
use serde_json::Value;

use crate::text::{py_float, py_repr};

/// `repr()` of a JSON value as Python prints the parsed YAML.
fn repr(value: &Value) -> String {
    match value {
        Value::Null => "None".to_owned(),
        Value::Bool(true) => "True".to_owned(),
        Value::Bool(false) => "False".to_owned(),
        Value::Number(number) => number.as_i64().map_or_else(
            || {
                number.as_u64().map_or_else(
                    || number.as_f64().map_or_else(|| number.to_string(), py_float),
                    |n| n.to_string(),
                )
            },
            |n| n.to_string(),
        ),
        Value::String(text) => py_repr(text),
        Value::Array(items) => {
            let parts: Vec<String> = items.iter().map(repr).collect();
            format!("[{}]", parts.join(", "))
        }
        Value::Object(map) => {
            let parts: Vec<String> = map
                .iter()
                .map(|(key, item)| format!("{}: {}", py_repr(key), repr(item)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
    }
}

/// `"too short"` wording shared by the length keywords: a limit of one reads "should be non-empty".
fn size_text(limit: u64, low: bool) -> &'static str {
    match (low, limit) {
        (true, 1) => "should be non-empty",
        (true, _) => "is too short",
        (false, 0) => "is expected to be empty",
        (false, _) => "is too long",
    }
}

fn plain(error: &ValidationError<'_>) -> String {
    let instance = repr(error.instance());
    match error.kind() {
        ValidationErrorKind::Required { property } => {
            format!("{} is a required property", repr(property))
        }
        ValidationErrorKind::Type { kind } => {
            let names: Vec<String> = match kind {
                TypeKind::Single(one) => vec![py_repr(one.as_str())],
                TypeKind::Multiple(set) => set.iter().map(|one| py_repr(one.as_str())).collect(),
            };
            format!("{instance} is not of type {}", names.join(", "))
        }
        ValidationErrorKind::Pattern { pattern } => {
            format!("{instance} does not match {}", py_repr(pattern))
        }
        ValidationErrorKind::Enum { options } => {
            format!("{instance} is not one of {}", repr(options))
        }
        ValidationErrorKind::Constant { expected_value } => {
            format!("{} was expected", repr(expected_value))
        }
        ValidationErrorKind::Minimum { limit } => {
            format!("{instance} is less than the minimum of {}", repr(limit))
        }
        ValidationErrorKind::Maximum { limit } => {
            format!("{instance} is greater than the maximum of {}", repr(limit))
        }
        ValidationErrorKind::ExclusiveMinimum { limit } => format!(
            "{instance} is less than or equal to the minimum of {}",
            repr(limit)
        ),
        ValidationErrorKind::ExclusiveMaximum { limit } => format!(
            "{instance} is greater than or equal to the maximum of {}",
            repr(limit)
        ),
        ValidationErrorKind::MinItems { limit } | ValidationErrorKind::MinLength { limit } => {
            format!("{instance} {}", size_text(*limit, true))
        }
        ValidationErrorKind::MaxItems { limit } | ValidationErrorKind::MaxLength { limit } => {
            format!("{instance} {}", size_text(*limit, false))
        }
        ValidationErrorKind::MinProperties { limit } => {
            let text = if *limit == 1 {
                "should be non-empty"
            } else {
                "does not have enough properties"
            };
            format!("{instance} {text}")
        }
        ValidationErrorKind::AnyOf { .. } => {
            format!("{instance} is not valid under any of the given schemas")
        }
        ValidationErrorKind::UniqueItems => format!("{instance} has non-unique elements"),
        ValidationErrorKind::Not { schema } => {
            format!("{instance} should not be valid under {}", repr(schema))
        }
        ValidationErrorKind::AdditionalProperties { unexpected } => {
            let mut names = unexpected.clone();
            names.sort();
            let verb = if names.len() == 1 { "was" } else { "were" };
            let shown: Vec<String> = names.iter().map(|name| py_repr(name)).collect();
            format!(
                "Additional properties are not allowed ({} {verb} unexpected)",
                shown.join(", ")
            )
        }
        _ => error.to_string(),
    }
}

/// The steps of a JSON pointer, unescaped.
fn steps(pointer: &str) -> Vec<String> {
    pointer
        .split('/')
        .skip(1)
        .map(|step| step.replace("~1", "/").replace("~0", "~"))
        .collect()
}

/// The schema path as Python prints it: `$ref` is not a step there.
fn schema_path(error: &ValidationError<'_>) -> String {
    let parts: Vec<String> = steps(&error.evaluation_path().to_string())
        .into_iter()
        .filter(|step| step != "$ref")
        .collect();
    format!("#/{}", parts.join("/"))
}

fn place(error: &ValidationError<'_>) -> String {
    steps(&error.instance_path().to_string()).join(".")
}

/// What an error says and where, with an `anyOf` shown as its deepest branch that is not "must be null".
fn shown<'e>(error: &'e ValidationError<'static>) -> &'e ValidationError<'static> {
    let ValidationErrorKind::AnyOf { context } = error.kind() else {
        return error;
    };
    let all: Vec<&ValidationError<'static>> = context.iter().flatten().collect();
    let not_null: Vec<&ValidationError<'static>> = all
        .iter()
        .copied()
        .filter(|branch| {
            !matches!(branch.kind(), ValidationErrorKind::Type { kind: TypeKind::Single(one) } if one.as_str() == "null")
        })
        .collect();
    let pool = if not_null.is_empty() { all } else { not_null };
    // The first of the deepest, as Python's `max` keeps the first of equals.
    let mut best: Option<&ValidationError<'static>> = None;
    for branch in pool {
        if best.is_none_or(|b| {
            steps(&branch.instance_path().to_string()).len()
                > steps(&b.instance_path().to_string()).len()
        }) {
            best = Some(branch);
        }
    }
    best.unwrap_or(error)
}

/// One problem line: the YAML path, what is wrong, and the schema path that said so.
#[must_use]
pub fn describe(error: &ValidationError<'static>, file: &str, brand_file: &str) -> String {
    let error = shown(error);
    let place = place(error);
    let place = if place.is_empty() { brand_file } else { &place };
    format!(
        "{place}: {} (schema {file} {})",
        plain(error),
        schema_path(error)
    )
}
