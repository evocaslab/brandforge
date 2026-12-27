//! `brandforge migrate`: rewrite a schema-1 `brand.yaml` as the grouped `schema: 2` shape.
//!
//! Port of `src/brandforge/migrate.py`. The conversion is mechanical and proven before anything is written: the new
//! text is parsed back and must give the same internal model as the old file. YAML comments are not carried over. The
//! YAML layout is that of `serde-saphyr`, not of `PyYAML`.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};
use similar::TextDiff;

use crate::inherit::{Document, EXTENDS_KEY};
use crate::light;
use crate::load::{BRAND_FILE, document, parse_brand};
use crate::scaffold::join;
use crate::text::py_repr;

const HEADER: &str = "# brand.yaml, schema 2 (pre-release). Migrated by `brandforge migrate`; comments of the schema-1 file are\n\
                      # not carried over (see git history).\n";

/// Why the kit was not migrated; nothing was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrateError(pub String);

impl std::fmt::Display for MigrateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for MigrateError {}

/// What a migration did, or would do.
#[derive(Debug)]
pub struct Migration {
    pub path: PathBuf,
    /// The file is already schema 2.
    pub already: bool,
    pub old: String,
    pub new: String,
    pub written: bool,
}

impl Migration {
    /// The unified diff from the old text to the new one; empty when nothing changes.
    #[must_use]
    pub fn diff(&self) -> String {
        if self.old == self.new {
            return String::new();
        }
        let path = self.path.display();
        TextDiff::from_lines(&self.old, &self.new)
            .unified_diff()
            .header(&format!("{path} (schema 1)"), &format!("{path} (schema 2)"))
            .to_string()
    }
}

/// Python's truthiness of a parsed YAML value.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}

fn repr(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => "None".to_owned(),
        Some(Value::Bool(true)) => "True".to_owned(),
        Some(Value::Bool(false)) => "False".to_owned(),
        Some(Value::String(text)) => py_repr(text),
        Some(other) => other.to_string(),
    }
}

/// Copy `from[key]` to `to[name]` when `wanted` says so.
fn carry(from: &Document, key: &str, to: &mut Document, name: &str, wanted: fn(&Value) -> bool) {
    if let Some(value) = from.get(key).filter(|value| wanted(value)) {
        to.insert(name.to_owned(), value.clone());
    }
}

/// The usage rules' `on:` alias becomes the canonical `background:` key.
fn background_for_on(node: &Value) -> Value {
    match node {
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, value)| {
                    let key = if key == "on" { "background" } else { key };
                    (key.to_owned(), background_for_on(value))
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(background_for_on).collect()),
        other => other.clone(),
    }
}

/// The schema-2 `outputs` block: `icons.background_role` and `exports`.
fn outputs(old: &Document) -> Document {
    let mut out = Map::new();
    let icon = |key: &str| old.get("icons").and_then(|icons| icons.get(key));
    let (role, source) = (icon("background_role"), icon("source"));
    if role.is_some() || source.is_some() {
        let mut icons = Map::new();
        if let Some(role) = role {
            icons.insert("background_role".to_owned(), role.clone());
        }
        if let Some(source) = source {
            icons.insert("source".to_owned(), source.clone());
        }
        out.insert("app_icons".to_owned(), Value::Object(icons));
    }
    carry(old, "exports", &mut out, "exports", truthy);
    out
}

/// A schema-1 document as the grouped schema-2 document.
fn to_schema_2(old: &Document) -> Document {
    let present = |value: &Value| !value.is_null();
    let mut type_tokens = Map::new();
    carry(old, "fonts", &mut type_tokens, "families", truthy);
    carry(
        old,
        "required_chars",
        &mut type_tokens,
        "required_chars",
        present,
    );
    let mut tokens = Map::new();
    carry(old, "roles", &mut tokens, "colour", present);
    if !type_tokens.is_empty() {
        tokens.insert("type".to_owned(), Value::Object(type_tokens));
    }
    carry(old, "tokens", &mut tokens, "custom", truthy);
    carry(old, "colour_map", &mut tokens, "colour_map", truthy);
    let mut identity = Map::new();
    for key in ["name", "tagline", "mission", "vision"] {
        carry(old, key, &mut identity, key, |_| true);
    }
    carry(old, "description", &mut identity, "description", truthy);
    carry(old, "values", &mut identity, "values", truthy);
    // an empty `voice:` or `cvd:` block still says the kit has one
    carry(old, "voice", &mut identity, "voice", |value| {
        !value.is_null()
    });

    let mut out = Map::new();
    out.insert("schema".to_owned(), Value::from(2));
    for key in ["profile", "languages", "default_language"] {
        carry(old, key, &mut out, key, |_| true);
    }
    out.insert("identity".to_owned(), Value::Object(identity));
    out.insert("tokens".to_owned(), Value::Object(tokens));
    carry(old, "assets", &mut out, "assets", |_| true);
    let outputs = outputs(old);
    if !outputs.is_empty() {
        out.insert("outputs".to_owned(), Value::Object(outputs));
    }
    let mut checks = Map::new();
    carry(old, "cvd", &mut checks, "cvd", |value| !value.is_null());
    for key in ["pairs", "budgets"] {
        carry(old, key, &mut checks, key, |value| {
            !value.is_null()
                && value.as_array().is_none_or(|items| !items.is_empty())
                && value.as_object().is_none_or(|map| !map.is_empty())
        });
    }
    if !checks.is_empty() {
        out.insert("checks".to_owned(), Value::Object(checks));
    }
    if let Some(book) = old.get("book").filter(|book| truthy(book)) {
        out.insert("book".to_owned(), background_for_on(book));
    }
    for key in ["development", "legal", "install"] {
        carry(old, key, &mut out, key, truthy);
    }
    out
}

fn model(text: &str, path: &Path) -> Result<Value, MigrateError> {
    let place = path.display();
    let brand = parse_brand(text, None).map_err(|error| {
        MigrateError(format!(
            "{place}: not a valid brand.yaml, fix it first (`brandforge check`): {error}"
        ))
    })?;
    serde_json::to_value(&brand).map_err(|error| MigrateError(format!("{place}: {error}")))
}

/// Migrate `<kit>/brand.yaml` to schema 2 (a no-op for a schema-2 file); `dry_run` writes nothing.
///
/// # Errors
///
/// [`MigrateError`] when the file cannot be read or written, is not a valid schema-1 kit, or uses `extends:` or `mark:`.
pub fn migrate(kit: &Path, dry_run: bool) -> Result<Migration, MigrateError> {
    let path = join(kit, BRAND_FILE);
    let place = path.display().to_string();
    let failed = |error: std::io::Error| MigrateError(format!("{place}: {error}"));
    let old = fs::read_to_string(&path).map_err(failed)?;
    let parsed =
        document(&old, &format!("{place}: ")).map_err(|error| MigrateError(error.to_string()))?;
    if parsed
        .get(EXTENDS_KEY)
        .is_some_and(|value| !value.is_null())
    {
        // The kit and its family must change schema together.
        return Err(MigrateError(format!(
            "{place}: a kit with `extends:` is not migrated; convert it and its family files together by hand"
        )));
    }
    if parsed.contains_key(light::KEY) {
        return Err(MigrateError(format!(
            "{place}: a kit with `mark:` (a generated mark) stays on schema 1; schema 2 has no such key"
        )));
    }
    let schema = parsed.get("schema");
    if schema.and_then(Value::as_i64) == Some(2) {
        model(&old, &path)?;
        return Ok(Migration {
            path,
            already: true,
            new: old.clone(),
            old,
            written: false,
        });
    }
    if schema.and_then(Value::as_i64) != Some(1) {
        return Err(MigrateError(format!(
            "{place}: `schema` is {}; only schema 1 can be migrated",
            repr(schema)
        )));
    }
    let before = model(&old, &path)?;
    let body = serde_saphyr::to_string(&Value::Object(to_schema_2(&parsed)))
        .map_err(|error| MigrateError(format!("{place}: {error}")))?;
    let new = format!("{HEADER}{body}");
    // The proof: both files give the same internal model.
    if model(&new, &path)? != before {
        return Err(MigrateError(format!(
            "{place}: the migrated file does not read back as the same brand (a bug); nothing written"
        )));
    }
    if !dry_run {
        crate::safe_write::write(&path, &new).map_err(failed)?;
    }
    Ok(Migration {
        path,
        already: false,
        old,
        new,
        written: !dry_run,
    })
}
