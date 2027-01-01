//! `install:` in brand.yaml: copies of generated files at the places that use them (a docs favicon, the README
//! header). `build --install` writes them and `build --check` reports the ones that differ.
//!
//! A Markdown source into a Markdown file replaces only what stands between two marker comments, so the rest of a
//! README stays the author's.

use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::build::GENERATED_DIR;
use crate::load::repo_root;
use crate::model::{Brand, Install};

pub const BEGIN: &str = "<!-- brandforge:begin -->";
pub const END: &str = "<!-- brandforge:end -->";

/// What one pass over the declared copies did.
#[derive(Debug, Clone, Default)]
pub struct Installed {
    /// Destinations written, or that would be with `dry`, as `install:` names them.
    pub changed: Vec<String>,
    pub current: Vec<String>,
}

/// Whether the path is relative and stays below where it starts.
fn plain(path: &str) -> bool {
    !path.is_empty()
        && Path::new(path)
            .components()
            .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
}

/// The destination below the repository; no link may lead out of it.
fn destination(root: &Path, kit: &Path, to: &str) -> Result<PathBuf, String> {
    if !plain(to) {
        return Err(format!(
            "install: {to}: name a path from the repository root, without `..`"
        ));
    }
    let path = root.join(to);
    if fs::symlink_metadata(&path).is_ok_and(|found| found.file_type().is_symlink()) {
        return Err(format!("install: {to} is a link; name the file itself"));
    }
    let existing = path.ancestors().skip(1).find(|dir| dir.exists());
    let real = existing
        .and_then(|dir| fs::canonicalize(dir).ok())
        .ok_or_else(|| format!("install: {to}: the folder cannot be read"))?;
    if !real.starts_with(root) {
        return Err(format!("install: {to} leads out of the repository"));
    }
    if real.starts_with(kit.join(GENERATED_DIR)) {
        return Err(format!("install: {to} is in the output directory"));
    }
    Ok(path)
}

/// `page` with `content` between the markers.
fn between_markers(page: &str, content: &str) -> Option<String> {
    let (head, rest) = page.split_once(BEGIN)?;
    let (_, tail) = rest.split_once(END)?;
    Some(format!(
        "{head}{BEGIN}\n{}\n{END}{tail}",
        content.trim_end()
    ))
}

fn wanted(install: &Install, source: &[u8], have: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let markdown = |path: &str| {
        Path::new(path)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
    };
    if !(markdown(&install.from) && markdown(&install.to)) {
        return Ok(source.to_vec());
    }
    let page = have
        .and_then(|have| std::str::from_utf8(have).ok())
        .unwrap_or_default();
    let content = String::from_utf8_lossy(source);
    between_markers(page, &content)
        .map(String::into_bytes)
        .ok_or_else(|| {
            format!(
                "install: {}: add the lines `{BEGIN}` and `{END}` where the content of {} goes",
                install.to, install.from
            )
        })
}

/// Bring every declared copy up to date with `generated/`; with `dry`, only list the ones that differ.
///
/// # Errors
///
/// A source that `build` did not make, a destination outside the repository, a Markdown file without the markers, or a
/// file that cannot be written.
pub fn install(kit: &Path, brand: &Brand, dry: bool) -> Result<Installed, String> {
    let mut done = Installed::default();
    if brand.install.is_empty() {
        return Ok(done);
    }
    let real_kit = fs::canonicalize(kit).map_err(|error| format!("{}: {error}", kit.display()))?;
    let root = repo_root(&real_kit);
    for entry in &brand.install {
        let from = &entry.from;
        if !plain(from) {
            return Err(format!(
                "install: {from}: name a file of {GENERATED_DIR}/, without `..`"
            ));
        }
        // omma:ignore[rust-fs-dynamic-path] `plain` above refuses `..` and absolute paths in `from`
        let source = match fs::read(real_kit.join(GENERATED_DIR).join(from)) {
            Ok(source) => source,
            // A check before the first build: `build --check` already lists the source as stale.
            Err(_) if dry => {
                done.changed.push(entry.to.clone());
                continue;
            }
            Err(error) => return Err(format!("install: {GENERATED_DIR}/{from}: {error}")),
        };
        let path = destination(&root, &real_kit, &entry.to)?;
        let have = fs::read(&path).ok();
        let new = wanted(entry, &source, have.as_deref())?;
        if have.as_deref() == Some(new.as_slice()) {
            done.current.push(entry.to.clone());
            continue;
        }
        if !dry {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("install: {}: {error}", entry.to))?;
            }
            crate::safe_write::write(&path, new)
                .map_err(|error| format!("install: {}: {error}", entry.to))?;
        }
        done.changed.push(entry.to.clone());
    }
    Ok(done)
}
