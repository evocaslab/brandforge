//! The `schema: 2` (grouped) file shape: turned into the schema-1 shape the model reads.
//!
//! Port of `src/brandforge/config2.py`. The document has already passed `brand.schema-2.json`.

use serde_json::{Map, Value};

use crate::inherit::Document;
use crate::text::py_repr;

/// Where a schema-1 field lives in a schema-2 file, for messages (longest prefix first).
const V2_PATHS: &[(&str, &str)] = &[
    ("icons.background_role", "outputs.app_icons.background_role"),
    ("icons.source", "outputs.app_icons.source"),
    ("roles.", "tokens.colour."),
    ("tokens.", "tokens.custom."),
    ("fonts.", "tokens.type.families."),
    ("pairs", "checks.pairs"),
    ("cvd", "checks.cvd"),
    ("budgets", "checks.budgets"),
    ("colour_map", "tokens.colour_map"),
    ("required_chars", "tokens.type.required_chars"),
    ("exports", "outputs.exports"),
    ("name", "identity.name"),
    ("tagline", "identity.tagline"),
    ("description", "identity.description"),
    ("mission", "identity.mission"),
    ("vision", "identity.vision"),
    ("values", "identity.values"),
    ("voice", "identity.voice"),
];

/// A problem line of the normalised model, with its path as the schema-2 file writes it.
#[must_use]
pub fn grouped_line(line: &str) -> String {
    V2_PATHS
        .iter()
        .find_map(|(old, new)| line.strip_prefix(old).map(|rest| format!("{new}{rest}")))
        .unwrap_or_else(|| line.to_owned())
}

fn palette_name(value: &str) -> Option<&str> {
    value.strip_prefix("{palette.")?.strip_suffix('}')
}

fn put(out: &mut Document, key: &str, value: Option<&Value>) {
    if let Some(value) = value.filter(|v| !v.is_null()) {
        out.insert(key.to_owned(), value.clone());
    }
}

/// The schema-1 document of a schema-2 document.
///
/// # Errors
///
/// The lines naming colour aliases that point at no palette entry.
pub fn normalise(document: &Document) -> Result<Document, Vec<String>> {
    let whole = Value::Object(document.clone());
    let at = |pointer: &str| whole.pointer(pointer);
    let palette = at("/tokens/palette").and_then(Value::as_object);
    let mut problems = Vec::new();
    let mut roles = Map::new();
    for (name, role) in at("/tokens/colour")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let mut spec = role.as_object().cloned().unwrap_or_default();
        for theme in ["light", "dark"] {
            let Some(value) = spec.get(theme).and_then(Value::as_str) else {
                continue;
            };
            let Some(entry) = palette_name(value) else {
                continue;
            };
            if let Some(colour) = palette.and_then(|p| p.get(entry)) {
                spec.insert(theme.to_owned(), colour.clone());
            } else {
                problems.push(format!(
                    "tokens.colour.{name}.{theme}: unknown palette entry {}",
                    py_repr(value)
                ));
            }
        }
        roles.insert(name.clone(), Value::Object(spec));
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    let mut out = Map::new();
    out.insert("schema".to_owned(), Value::from(1));
    put(&mut out, "extends", at("/extends"));
    for key in [
        "profile",
        "languages",
        "default_language",
        "assets",
        "book",
        "development",
        "legal",
        "install",
    ] {
        put(&mut out, key, at(&format!("/{key}")));
    }
    for key in [
        "name",
        "tagline",
        "description",
        "mission",
        "vision",
        "values",
        "voice",
    ] {
        put(&mut out, key, at(&format!("/identity/{key}")));
    }
    out.insert("roles".to_owned(), Value::Object(roles));
    put(&mut out, "pairs", at("/checks/pairs"));
    put(&mut out, "cvd", at("/checks/cvd"));
    put(&mut out, "budgets", at("/checks/budgets"));
    put(&mut out, "fonts", at("/tokens/type/families"));
    put(
        &mut out,
        "required_chars",
        at("/tokens/type/required_chars"),
    );
    put(&mut out, "tokens", at("/tokens/custom"));
    put(&mut out, "colour_map", at("/tokens/colour_map"));
    put(&mut out, "exports", at("/outputs/exports"));
    let role = at("/outputs/app_icons/background_role");
    let source = at("/outputs/app_icons/source");
    if role.is_some() || source.is_some() {
        let mut icons = Map::new();
        if let Some(role) = role {
            icons.insert("background_role".to_owned(), role.clone());
        }
        if let Some(source) = source {
            icons.insert("source".to_owned(), source.clone());
        }
        out.insert("icons".to_owned(), Value::Object(icons));
    }
    Ok(out)
}
