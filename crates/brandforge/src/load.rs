//! Reading `brand.yaml`: YAML to a document, the `extends:` chain, the JSON Schema, then the model and its rules.
//!
//! Port of the loading half of `src/brandforge/config.py`. The schemas are the ones the Python tool generates, so both
//! accept the same shapes; a shape error is worded byte for byte as Python's `jsonschema` words it (`schema_msg`).

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use jsonschema::Validator;
use serde_json::Value;

use crate::grouped::{grouped_line, normalise};
use crate::inherit::{self, Document, ExtendsError, ReadError};
use crate::light;
use crate::model::Brand;
use crate::rules::{cross_field_problems, field_problems};
use crate::schema_msg::problem_line;

pub const BRAND_FILE: &str = "brand.yaml";
pub const KIT_DIR: &str = "brand";
const SCHEMA_1: &str = include_str!("../assets/brand.schema.json");
const SCHEMA_2: &str = include_str!("../assets/brand.schema-2.json");
const SCHEMA_LIGHT: &str = include_str!("../assets/brand.schema-light.json");

/// `brand.yaml` is missing, not YAML, or does not match the model: one line per problem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError {
    pub problems: Vec<String>,
}

impl ConfigError {
    fn one(line: impl Into<String>) -> Self {
        Self {
            problems: vec![line.into()],
        }
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.problems.join("; "))
    }
}

impl std::error::Error for ConfigError {}

pub(crate) fn document(text: &str, place: &str) -> Result<Document, ConfigError> {
    let value: Value = serde_saphyr::from_str(text)
        .map_err(|error| ConfigError::one(format!("{place}not valid YAML: {error}")))?;
    if let Value::Object(map) = value {
        return Ok(map);
    }
    let place = if place.is_empty() {
        "brand.yaml: "
    } else {
        place
    };
    Err(ConfigError::one(format!(
        "{place}must be a mapping at the top level"
    )))
}

fn read_family(path: &Path) -> Result<Document, ReadError> {
    let text = fs::read_to_string(path).map_err(ReadError::Io)?;
    document(&text, &format!("family file {}: ", path.display()))
        .map_err(|error| ReadError::Document(error.problems))
}

/// A compiled schema and its parsed text (the messages read the key order of the file).
type Compiled = (Validator, Value);

fn compile(text: &str) -> Option<Compiled> {
    let schema: Value = serde_json::from_str(text).ok()?;
    let validator = jsonschema::draft202012::new(&schema).ok()?;
    Some((validator, schema))
}

/// The built-in schemas.
#[derive(Clone, Copy)]
enum Schema {
    Flat,
    Grouped,
    /// A kit with `mark:`, before [`light::expand`] fills it.
    Light,
}

fn schema_problems(document: &Value, which: Schema) -> Vec<String> {
    static FLAT: OnceLock<Option<Compiled>> = OnceLock::new();
    static GROUPED: OnceLock<Option<Compiled>> = OnceLock::new();
    static LIGHT: OnceLock<Option<Compiled>> = OnceLock::new();
    let (cell, text, file) = match which {
        Schema::Flat => (&FLAT, SCHEMA_1, "brand.schema.json"),
        Schema::Grouped => (&GROUPED, SCHEMA_2, "brand.schema-2.json"),
        Schema::Light => (&LIGHT, SCHEMA_LIGHT, "brand.schema-light.json"),
    };
    let Some((validator, schema)) = cell.get_or_init(|| compile(text)) else {
        return vec![format!("{file}: the built-in schema does not compile")];
    };
    let mut lines: Vec<String> = validator
        .iter_errors(document)
        .map(|error| problem_line(&error.to_owned(), schema, file, BRAND_FILE))
        .collect();
    lines.sort();
    lines
}

/// The nearest parent of `directory` with `.git`; without one, the parent of `directory`.
pub(crate) fn repo_root(directory: &Path) -> PathBuf {
    directory
        .ancestors()
        .find(|dir| dir.join(".git").exists())
        .or_else(|| directory.parent())
        .unwrap_or(directory)
        .to_path_buf()
}

pub(crate) fn extend(
    document: Document,
    source: Option<&Path>,
) -> Result<inherit::Resolved, ConfigError> {
    if document
        .get(inherit::EXTENDS_KEY)
        .is_none_or(Value::is_null)
    {
        return Ok(inherit::Resolved {
            document,
            family_dirs: Vec::new(),
        });
    }
    let Some(source) = source else {
        return Err(ConfigError::one(
            "extends: a kit that extends a family file is read from its path (load_brand)",
        ));
    };
    let path = fs::canonicalize(source)
        .map_err(|error| ConfigError::one(format!("extends: {}: {error}", source.display())))?;
    let root = repo_root(path.parent().unwrap_or(&path));
    inherit::resolve(&document, &path, &root, &read_family).map_err(|error| match error {
        ExtendsError::Chain(line) => ConfigError::one(format!("extends: {line}")),
        ExtendsError::Document(problems) => ConfigError { problems },
    })
}

/// Fill a kit that has `mark:`; `None` for any other kit, which stays as it is.
fn lighten(document: &mut Document, version: u8) -> Result<Option<light::Spec>, ConfigError> {
    if !document.contains_key(light::KEY) {
        return Ok(None);
    }
    if version == 2 {
        return Err(ConfigError::one(format!(
            "{}: a generated mark needs `schema: 1`",
            light::KEY
        )));
    }
    let problems = schema_problems(&Value::Object(document.clone()), Schema::Light);
    if !problems.is_empty() {
        return Err(ConfigError { problems });
    }
    light::expand(document).map(Some).map_err(ConfigError::one)
}

/// Parse `brand.yaml` text; `source` (the file's path) is needed to follow an `extends:` chain.
///
/// # Errors
///
/// [`ConfigError`] when the text is not a kit that fits the schema and the model rules.
pub fn parse_brand(text: &str, source: Option<&Path>) -> Result<Brand, ConfigError> {
    let mut resolved = extend(document(text, "")?, source)?;
    let version = match resolved.document.get("schema").and_then(Value::as_i64) {
        Some(2) => 2,
        _ => 1,
    };
    let generated_mark = lighten(&mut resolved.document, version)?;
    let whole = Value::Object(resolved.document);
    let schema = if version == 2 {
        Schema::Grouped
    } else {
        Schema::Flat
    };
    let problems = schema_problems(&whole, schema);
    if !problems.is_empty() {
        return Err(ConfigError { problems });
    }
    let Value::Object(mut document) = whole else {
        return Err(ConfigError::one(
            "brand.yaml: must be a mapping at the top level",
        ));
    };
    let profile_given = document.contains_key("profile");
    let grouped = version == 2;
    if grouped {
        document = normalise(&document).map_err(|problems| ConfigError { problems })?;
    }
    let mut brand: Brand = serde_json::from_value(Value::Object(document))
        .map_err(|error| ConfigError::one(format!("brand.yaml: {error}")))?;
    brand.family_dirs = resolved.family_dirs;
    brand.profile_given = profile_given;

    let fields = field_problems(&brand);
    if !fields.is_empty() {
        let problems = fields
            .into_iter()
            .map(|p| {
                // Schema 1 keeps pydantic's prefix; schema 2 drops it, as the Python tool does.
                if grouped {
                    grouped_line(&format!("{}: {}", p.place, p.message))
                } else {
                    format!("{}: Value error, {}", p.place, p.message)
                }
            })
            .collect();
        return Err(ConfigError { problems });
    }
    if let Some(spec) = generated_mark {
        light::draw(&mut brand, &spec).map_err(ConfigError::one)?;
    }
    let problems = cross_field_problems(&brand);
    if problems.is_empty() {
        return Ok(brand);
    }
    Err(if grouped {
        ConfigError {
            problems: problems.iter().map(|line| grouped_line(line)).collect(),
        }
    } else {
        ConfigError::one(format!("brand.yaml: Value error, {}", problems.join("; ")))
    })
}

/// The kit directory: `directory` itself or `directory/brand`.
///
/// # Errors
///
/// When neither holds a `brand.yaml`.
pub fn find_kit(directory: &Path) -> Result<PathBuf, ConfigError> {
    let below = if directory == Path::new(".") {
        PathBuf::from(KIT_DIR)
    } else {
        directory.join(KIT_DIR)
    };
    [directory, below.as_path()]
        .into_iter()
        .find(|dir| dir.join(BRAND_FILE).is_file())
        .map(Path::to_path_buf)
        .ok_or_else(|| {
            ConfigError::one(format!(
                "no {BRAND_FILE} in {} or {} (create one with `brandforge init`)",
                directory.display(),
                below.display()
            ))
        })
}

/// Read the kit's `brand.yaml`.
///
/// # Errors
///
/// [`ConfigError`] when the file cannot be read or is not a valid kit.
pub fn load_brand(kit: &Path) -> Result<Brand, ConfigError> {
    let path = kit.join(BRAND_FILE);
    let text = fs::read_to_string(&path)
        .map_err(|error| ConfigError::one(format!("{}: {error}", path.display())))?;
    parse_brand(&text, Some(&path))
}
