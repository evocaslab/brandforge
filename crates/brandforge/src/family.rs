//! Light kits of a family: `init --light --family` writes a kit that inherits the family brand file, and
//! `family-update` brings a vendored copy of that file up to date.
//!
//! A family file inside the repository is named by `extends:` as it is. One from elsewhere (another repo) is copied,
//! with the files it names, into `brand/family/`: a build never reads outside the repository or fetches anything.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use similar::TextDiff;

use crate::inherit::{self, Document, EXTENDS_KEY};
use crate::light::Notice;
use crate::load::{BRAND_FILE, KIT_DIR, document, load_brand, repo_root};
use crate::scaffold::{ScaffoldError, join, write_file};
use crate::sketch::Shape;

/// Where a family file from outside the repository is copied to, inside the kit.
pub const VENDOR_DIR: &str = "family";

/// What a family member has of its own.
#[derive(Debug, Clone, Copy)]
pub struct FamilyInit<'a> {
    pub name: &'a str,
    pub tagline: &'a str,
    pub letters: Option<&'a str>,
    pub shape: Option<Shape>,
    pub profile: &'a str,
    /// The family brand file.
    pub family: &'a Path,
}

/// One file of a vendored family and what the update does to it.
#[derive(Debug, Clone)]
pub struct Change {
    pub path: PathBuf,
    pub new: Vec<u8>,
    /// The unified diff, or one line for a file that is not text; empty when the copy is current.
    pub diff: String,
}

fn invalid(why: impl Into<String>) -> ScaffoldError {
    ScaffoldError::Invalid(why.into())
}

fn io_at(path: &Path) -> impl FnOnce(std::io::Error) -> ScaffoldError {
    let path = path.to_path_buf();
    move |error| ScaffoldError::Io(path, error)
}

fn read_document(path: &Path) -> Result<Document, ScaffoldError> {
    let text = fs::read_to_string(path).map_err(io_at(path))?;
    document(&text, &format!("{}: ", path.display())).map_err(|error| invalid(error.to_string()))
}

/// The family file and every file it names, as (path relative to the family's folder, bytes).
fn family_files(source: &Path) -> Result<Vec<(String, Vec<u8>)>, ScaffoldError> {
    let family = read_document(source)?;
    if family
        .get(EXTENDS_KEY)
        .is_some_and(|value| !value.is_null())
    {
        return Err(invalid(format!(
            "{}: a family file that extends another cannot be copied; keep it in the repository and name it with \
             `--family`",
            source.display()
        )));
    }
    let version = family.get("schema").and_then(Value::as_i64).unwrap_or(1);
    let mut named = Vec::new();
    inherit::each_path(&mut Value::Object(family), version, &mut |value| {
        if let Some(text) = value.as_str() {
            named.push(text.replace('\\', "/"));
        }
    });
    let folder = source.parent().unwrap_or_else(|| Path::new("."));
    let folder = fs::canonicalize(folder).map_err(io_at(folder))?;
    let file_name = source.file_name().map_or_else(
        || BRAND_FILE.to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    let mut out = vec![(file_name, fs::read(source).map_err(io_at(source))?)];
    for rel in named {
        // `generated/` is the member's own output; an absolute path or a URL is refused by `check`, as in the family.
        let first = rel.split('/').next().unwrap_or_default();
        if rel.is_empty()
            || rel.starts_with('/')
            || rel.starts_with("generated/")
            || first.contains(':')
        {
            continue;
        }
        let rel = inherit::normalise_posix(&rel);
        if rel == ".." || rel.starts_with("../") {
            return Err(invalid(format!(
                "{}: {rel} is outside the family's folder, so it cannot be copied with it",
                source.display()
            )));
        }
        if out.iter().any(|(have, _)| *have == rel) {
            continue;
        }
        let file = folder.join(&rel);
        let resolved = fs::canonicalize(&file).map_err(io_at(&file))?;
        if !resolved.starts_with(&folder) {
            return Err(invalid(format!(
                "{}: {rel} is a link out of the family's folder",
                source.display()
            )));
        }
        out.push((rel, fs::read(&resolved).map_err(io_at(&resolved))?));
    }
    Ok(out)
}

fn difference(path: &Path, old: Option<&[u8]>, new: &[u8]) -> String {
    if old == Some(new) {
        return String::new();
    }
    let shown = path.display();
    let old_text = old.map_or(Ok(""), std::str::from_utf8);
    match (old_text, std::str::from_utf8(new)) {
        (Ok(before), Ok(after)) => TextDiff::from_lines(before, after)
            .unified_diff()
            .header(&format!("{shown} (vendored)"), &format!("{shown} (family)"))
            .to_string(),
        _ => format!("{shown}: a binary file differs\n"),
    }
}

/// `path` as `extends:` writes it, from the directory `from`; both are real paths.
fn relative(path: &Path, from: &Path) -> String {
    let path: Vec<_> = path.components().collect();
    let from: Vec<_> = from.components().collect();
    let common = path.iter().zip(&from).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<String> = from.iter().skip(common).map(|_| "..".to_owned()).collect();
    parts.extend(
        path.iter()
            .skip(common)
            .map(|part| part.as_os_str().to_string_lossy().into_owned()),
    );
    parts.join("/")
}

/// Write `<directory>/brand/brand.yaml` of a family member. Returns the files written and what the kit will not get.
///
/// # Errors
///
/// A brand.yaml is there and `force` is off, the family file cannot be used, or the merged kit is not valid. Nothing
/// new stays behind then.
pub fn init_family(
    directory: &Path,
    force: bool,
    values: &FamilyInit,
) -> Result<(Vec<PathBuf>, Vec<Notice>), ScaffoldError> {
    let kit = join(directory, KIT_DIR);
    let target = kit.join(BRAND_FILE);
    if target.exists() && !force {
        return Err(ScaffoldError::Exists(target));
    }
    let source = fs::canonicalize(values.family).map_err(io_at(values.family))?;
    let had_kit = kit.is_dir();
    fs::create_dir_all(&kit).map_err(io_at(&kit))?;
    let real_kit = fs::canonicalize(&kit).map_err(io_at(&kit))?;
    let before = fs::read(&target).ok();

    let mut written = Vec::new();
    let result = write_member(&real_kit, &kit, &source, values, &mut written);
    if result.is_err() {
        // Leave the folder as it was: a half-made kit would not load.
        for path in &written {
            let _ = fs::remove_file(path);
        }
        if let Some(before) = before {
            let _ = fs::write(&target, before);
        }
        if !had_kit {
            let _ = fs::remove_dir_all(&kit);
        }
    }
    result.map(|notices| (written, notices))
}

fn write_member(
    real_kit: &Path,
    kit: &Path,
    source: &Path,
    values: &FamilyInit,
    written: &mut Vec<PathBuf>,
) -> Result<Vec<Notice>, ScaffoldError> {
    let root = repo_root(real_kit);
    let extends = if source.starts_with(&root) {
        relative(source, real_kit)
    } else {
        let mut main = String::new();
        for (rel, bytes) in family_files(source)? {
            if main.is_empty() {
                main = format!("{VENDOR_DIR}/{rel}");
            }
            let path = kit.join(VENDOR_DIR).join(&rel);
            if !path.exists() {
                written.push(path.clone());
            }
            write_file(&path, &bytes)?;
        }
        main
    };
    // A JSON string is a YAML double-quoted one.
    let quoted = |text: &str| Value::from(text).to_string();
    let mut mark = String::new();
    if let Some(letters) = values.letters {
        mark = mark + "\n  letters: " + &quoted(letters);
    }
    if let Some(shape) = values.shape {
        mark = mark + "\n  shape: " + shape.name();
    }
    if mark.is_empty() {
        " {}".clone_into(&mut mark);
    }
    let text = format!(
        "# A light kit of a family: the colours and the rest come from the file in `extends:`.\n\
         schema: 1\nprofile: {}\nextends: {}\nname: {}\ntagline: {}\nmark:{mark}\n",
        values.profile,
        quoted(&extends),
        quoted(values.name),
        quoted(values.tagline),
    );
    let target = kit.join(BRAND_FILE);
    if !target.exists() {
        written.push(target.clone());
    }
    write_file(&target, text.as_bytes())?;
    let brand = load_brand(kit).map_err(|error| invalid(error.to_string()))?;
    Ok(brand.notices)
}

/// What bringing the vendored family of the kit up to `from` changes. Writes nothing.
///
/// # Errors
///
/// The kit has no `extends:`, its family file is outside the repository, or `from` cannot be used.
pub fn plan_update(kit: &Path, from: &Path) -> Result<Vec<Change>, ScaffoldError> {
    let own = read_document(&kit.join(BRAND_FILE))?;
    let Some(extends) = own
        .get(EXTENDS_KEY)
        .and_then(Value::as_str)
        .or(Some(BRAND_FILE))
    else {
        return Err(invalid(format!(
            "{}: the kit has no `extends:`, so it has no family file to update",
            kit.join(BRAND_FILE).display()
        )));
    };
    let real_kit = fs::canonicalize(kit).map_err(io_at(kit))?;
    let vendored = kit.join(extends);
    let real = fs::canonicalize(&vendored).map_err(io_at(&vendored))?;
    let source = fs::canonicalize(from).map_err(io_at(from))?;
    if false && real == source {
        return Err(invalid(format!(
            "{}: the kit reads this file directly; there is no copy to update",
            from.display()
        )));
    }
    if !real.starts_with(repo_root(&real_kit)) {
        return Err(invalid(format!(
            "{extends}: the family file is outside the repository"
        )));
    }
    let folder = vendored.parent().unwrap_or(kit);
    let real_folder = real.parent().unwrap_or(&real_kit);
    let mut changes = Vec::new();
    for (at, (rel, new)) in family_files(&source)?.into_iter().enumerate() {
        // The family file keeps the name `extends:` uses, whatever it is called at the source.
        let path = if at == 0 {
            vendored.clone()
        } else {
            folder.join(&rel)
        };
        // A new file has no real path yet: the nearest part that is there (a link counts, even one to nothing)
        // decides where a write would land.
        let there = path
            .ancestors()
            .find(|part| fs::symlink_metadata(part).is_ok());
        if !there
            .and_then(|part| fs::canonicalize(part).ok())
            .is_some_and(|real| real.starts_with(real_folder))
        {
            return Err(invalid(format!(
                "{}: a link out of the family's folder",
                path.display()
            )));
        }
        let old = fs::read(&path).ok();
        let diff = difference(&path, old.as_deref(), &new);
        changes.push(Change { path, new, diff });
    }
    Ok(changes)
}

/// Write the changes and load the kit; a kit that no longer loads gets its old files back.
///
/// # Errors
///
/// A file cannot be written, or the kit is not valid with the new family.
pub fn apply_update(kit: &Path, changes: &[Change]) -> Result<Vec<Notice>, ScaffoldError> {
    let mut before: Vec<(&Path, Option<Vec<u8>>)> = Vec::new();
    let result = changes
        .iter()
        .filter(|change| !change.diff.is_empty())
        .try_for_each(|change| {
            before.push((&change.path, fs::read(&change.path).ok()));
            write_file(&change.path, &change.new)
        })
        .and_then(|()| load_brand(kit).map_err(|error| invalid(error.to_string())));
    match result {
        Ok(brand) => Ok(brand.notices),
        Err(error) => {
            for (path, old) in before {
                let _ = match old {
                    Some(old) => fs::write(path, old),
                    None => fs::remove_file(path),
                };
            }
            Err(error)
        }
    }
}
