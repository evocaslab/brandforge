//! `extends:` in brand.yaml: a kit inherits a family brand file and overrides parts of it.
//!
//! Port of `src/brandforge/inherit.py`; the file reader is passed in, so the rules are testable without files.

use std::io;
use std::path::{Component, Path, PathBuf};

use serde_json::{Map, Value};

use crate::text::py_repr;

pub const EXTENDS_KEY: &str = "extends";
const GENERATED_PREFIX: &str = "generated/";

/// A parsed brand file.
pub type Document = Map<String, Value>;

/// Why a family file could not be used.
#[derive(Debug)]
pub enum ReadError {
    /// The file cannot be read.
    Io(io::Error),
    /// The file was read but is not a brand document; the lines say why.
    Document(Vec<String>),
}

/// Why an `extends:` chain was not followed.
#[derive(Debug)]
pub enum ExtendsError {
    /// Bad value, missing parent, cycle, outside the repository or schema mismatch.
    Chain(String),
    /// A family file is not a brand document.
    Document(Vec<String>),
}

#[derive(Debug)]
pub struct Resolved {
    /// The merged document; `extends` is the kit's own value.
    pub document: Document,
    /// Family directories relative to the kit, nearest first (`../family`).
    pub family_dirs: Vec<String>,
}

/// `over` on top of `base`: maps merge by key, recursively; anything else replaces; `null` unsets a key.
#[must_use]
pub fn merge(base: Option<&Value>, over: &Value) -> Value {
    let Value::Object(over) = over else {
        return over.clone();
    };
    let mut out = match base {
        Some(Value::Object(base)) => base.clone(),
        _ => Map::new(),
    };
    for (key, value) in over {
        if value.is_null() {
            out.shift_remove(key);
        } else {
            let merged = merge(out.get(key), value);
            out.insert(key.clone(), merged);
        }
    }
    Value::Object(out)
}

/// `posixpath.normpath` of a relative path.
#[must_use]
pub fn normalise_posix(path: &str) -> String {
    let absolute = path.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            ".." if absolute => {}
            part => parts.push(part),
        }
    }
    let joined = parts.join("/");
    match (absolute, joined.is_empty()) {
        (true, _) => format!("/{joined}"),
        (false, true) => ".".to_owned(),
        (false, false) => joined,
    }
}

fn join_posix(prefix: &str, rel: &str) -> String {
    normalise_posix(&format!("{prefix}/{rel}"))
}

fn rebase_value(value: &mut Value, prefix: &str) {
    let Value::String(text) = value else {
        return;
    };
    if text.is_empty() {
        return;
    }
    let rel = text.replace('\\', "/");
    // Absolute or a URL: the checks refuse it as they would in the family. `generated/`: the kit's own output.
    let first = rel.split('/').next().unwrap_or_default();
    if rel.starts_with('/') || rel.starts_with(GENERATED_PREFIX) || first.contains(':') {
        return;
    }
    *text = join_posix(prefix, &rel);
}

fn rebase_key(node: &mut Value, key: &str, prefix: &str) {
    if let Some(value) = node.get_mut(key) {
        rebase_value(value, prefix);
    }
}

fn items(node: Option<&mut Value>) -> impl Iterator<Item = &mut Value> {
    node.and_then(Value::as_array_mut).into_iter().flatten()
}

fn values(node: Option<&mut Value>) -> impl Iterator<Item = &mut Value> {
    node.and_then(Value::as_object_mut)
        .into_iter()
        .flat_map(Map::values_mut)
}

/// A copy of a family document with every file path made relative to the kit (`prefix`: family dir from the kit).
#[must_use]
pub fn rebase(document: &Document, version: i64, prefix: &str) -> Document {
    let mut out = Value::Object(document.clone());
    if !prefix.is_empty() && prefix != "." {
        for asset in items(out.get_mut("assets")) {
            rebase_key(asset, "path", prefix);
            rebase_key(asset, "dark_path", prefix);
        }
        let families = if version == 2 {
            "/tokens/type/families"
        } else {
            "/fonts"
        };
        for font in values(out.pointer_mut(families)) {
            rebase_key(font, "license_file", prefix);
            for file in items(font.get_mut("files")) {
                rebase_key(file, "path", prefix);
            }
        }
        if let Some(legal) = out.get_mut("legal") {
            rebase_key(legal, "license_file", prefix);
            for asset in values(legal.get_mut("assets")) {
                rebase_key(asset, "license_file", prefix);
            }
        }
        for download in items(out.pointer_mut("/book/downloads")) {
            rebase_key(download, "path", prefix);
        }
        for section in items(out.pointer_mut("/book/sections")) {
            for file in values(section.get_mut("files")) {
                rebase_value(file, prefix);
            }
        }
        for item in items(out.pointer_mut("/development/items")) {
            for variant in items(item.get_mut("variants")) {
                rebase_key(variant, "path", prefix);
            }
        }
    }
    match out {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

/// Why an `extends:` value is refused: it must be a relative path to a file in the repository.
fn extends_problem(value: &Value) -> Result<&str, String> {
    let Some(text) = value.as_str().filter(|t| !t.trim().is_empty()) else {
        return Err("must be a relative path to a family brand file".to_owned());
    };
    let rel = text.replace('\\', "/");
    if rel.contains("://") || rel.split('/').next().unwrap_or_default().contains(':') {
        Err(format!(
            "{} is a URL or has a drive letter; vendor the family file into the repo and name its path",
            py_repr(text)
        ))
    } else if rel.starts_with('/') {
        Err(format!(
            "{} is absolute; name the family file relative to this brand.yaml",
            py_repr(text)
        ))
    } else {
        Ok(text)
    }
}

/// `os.path.normpath`: lexical, so a `..` removes the part before it.
fn normalise(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            part => out.push(part),
        }
    }
    out
}

fn shown(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
}

/// The path from directory `base` to directory `target`, both normalised and absolute.
fn relative(target: &Path, base: &Path) -> String {
    let target: Vec<Component> = target.components().collect();
    let base: Vec<Component> = base.components().collect();
    let common = target.iter().zip(&base).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<String> = base.iter().skip(common).map(|_| "..".to_owned()).collect();
    parts.extend(
        target
            .iter()
            .skip(common)
            .map(|c| c.as_os_str().to_string_lossy().into_owned()),
    );
    if parts.is_empty() {
        ".".to_owned()
    } else {
        parts.join("/")
    }
}

fn schema_repr(document: &Document) -> String {
    match document.get("schema") {
        None | Some(Value::Null) => "None".to_owned(),
        Some(Value::String(text)) => py_repr(text),
        Some(other) => other.to_string(),
    }
}

type Reader<'a> = &'a dyn Fn(&Path) -> Result<Document, ReadError>;

/// `document` (read from `path`) with its `extends:` chain merged in. `path` and `root` are absolute.
///
/// # Errors
///
/// When the chain cannot be followed or a family file is not a brand document.
pub fn resolve(
    document: &Document,
    path: &Path,
    root: &Path,
    read: Reader<'_>,
) -> Result<Resolved, ExtendsError> {
    follow(&normalise(path), &normalise(root), read, &[], document)
}

/// A family's `values` are implied in its kits, never copied: a kit lists only its own (1-5).
fn without_values(mut document: Document) -> Document {
    document.shift_remove("values");
    if let Some(Value::Object(identity)) = document.get_mut("identity") {
        identity.shift_remove("values");
    }
    document
}

fn follow(
    path: &Path,
    root: &Path,
    read: Reader<'_>,
    chain: &[PathBuf],
    document: &Document,
) -> Result<Resolved, ExtendsError> {
    let Some(value) = document.get(EXTENDS_KEY).filter(|v| !v.is_null()) else {
        return Ok(Resolved {
            document: document.clone(),
            family_dirs: Vec::new(),
        });
    };
    let here = shown(path, root);
    let refuse = |text: String| ExtendsError::Chain(format!("{here}: {text}"));
    let value = extends_problem(value).map_err(refuse)?;
    let directory = path.parent().unwrap_or(root);
    let parent = normalise(&directory.join(value));
    if !parent.starts_with(root) {
        return Err(refuse(format!(
            "{} leaves the repository ({}); vendor the family file into the repo",
            py_repr(value),
            root.display()
        )));
    }
    let mut seen = chain.to_vec();
    seen.push(path.to_path_buf());
    if let Some(start) = seen.iter().position(|p| *p == parent) {
        let cycle: Vec<String> = seen
            .iter()
            .skip(start)
            .chain(std::iter::once(&parent))
            .map(|p| shown(p, root))
            .collect();
        return Err(refuse(format!(
            "the extends chain is a cycle: {}",
            cycle.join(" -> ")
        )));
    }
    let parent_document = read(&parent).map_err(|error| match error {
        ReadError::Io(error) => {
            let reason = error.to_string();
            let reason = reason.split(" (os error").next().unwrap_or_default();
            refuse(format!(
                "the family file {} ({}) cannot be read: {reason}",
                py_repr(value),
                shown(&parent, root)
            ))
        }
        ReadError::Document(lines) => ExtendsError::Document(lines),
    })?;
    if parent_document.get("schema") != document.get("schema") {
        return Err(refuse(format!(
            "`schema` is {} but the family file {} has {}; a kit and its family must use the same schema version",
            schema_repr(document),
            shown(&parent, root),
            schema_repr(&parent_document)
        )));
    }
    let inherited = follow(&parent, root, read, &seen, &parent_document)?;
    let prefix = relative(parent.parent().unwrap_or(root), directory);
    let version = document.get("schema").and_then(Value::as_i64).unwrap_or(1);
    let rebased = Value::Object(without_values(rebase(
        &inherited.document,
        version,
        &prefix,
    )));
    let merged = merge(Some(&rebased), &Value::Object(document.clone()));
    let mut family_dirs: Vec<String> = Vec::new();
    let nearer = std::iter::once(prefix.clone()).chain(
        inherited
            .family_dirs
            .iter()
            .map(|dir| join_posix(&prefix, dir)),
    );
    for dir in nearer {
        if dir != "." && !family_dirs.contains(&dir) {
            family_dirs.push(dir);
        }
    }
    Ok(Resolved {
        document: match merged {
            Value::Object(map) => map,
            _ => Map::new(),
        },
        family_dirs,
    })
}
