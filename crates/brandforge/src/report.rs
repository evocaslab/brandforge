//! `brandforge report`: which repos of an HQ registry have a brand kit, and in what state (port of `report.py`).
//!
//! Read-only: it reads the registry YAML and each clone, and never writes anywhere.
//!
//! The error and warning counts of a kit come from `check`, which is not ported yet. [`make_report`] therefore takes
//! them from a `counts` function the caller supplies (the command line will pass the real check once it exists); the
//! rest (registry, clone walk, web detection, profile must-haves, stale files, invalid kits) is computed here and
//! compared with the Python output by `tests/parity_report.rs`.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;
use serde::Serialize;
use serde_json::Value;

use crate::build::{self, GENERATED_DIR};
use crate::light::{Tile, near_colours, shapes};
use crate::load::{BRAND_FILE, load_brand};
use crate::model::{Form, Profile};

const SKIP_DIRS: [&str; 9] = [
    "node_modules",
    ".git",
    ".venv",
    "target",
    ".worktrees",
    "dist",
    "build",
    "__pycache__",
    "templates",
];
const MAX_DEPTH: usize = 5;
const WEB_TAGS: [&str; 8] = [
    "vue", "web", "react", "svelte", "html", "frontend", "nuxt", "next",
];
const WEB_FILES: [&str; 7] = [
    "favicon.svg",
    "favicon.ico",
    "png/apple-touch-icon.png",
    "png/icon-192.png",
    "png/icon-512.png",
    "png/icon-maskable-512.png",
    "tokens.css",
];

/// `owner/name` of a repo URL (`https://host/owner/name.git`, `git@host:owner/name`).
fn repo_name(url: &str) -> Option<String> {
    let pattern = Regex::new(r"[:/]([^/:]+)/([^/]+?)(?:\.git)?/?$").ok()?;
    let found = pattern.captures(url)?;
    Some(format!("{}/{}", &found[1], &found[2]))
}

/// One kit's state; the order is the worst-first order of a repo's status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Ok,
    Warnings,
    Errors,
    Invalid,
    NoKit,
    NotCloned,
}

impl Status {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Warnings => "warnings",
            Self::Errors => "errors",
            Self::Invalid => "invalid",
            Self::NoKit => "no-kit",
            Self::NotCloned => "not-cloned",
        }
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct KitReport {
    pub path: String,
    /// `profile:` of brand.yaml; `None` when the file does not load.
    pub profile: Option<String>,
    pub status: Status,
    pub errors: usize,
    pub warnings: usize,
    pub missing_forms: Vec<String>,
    pub missing_files: Vec<String>,
    pub stale: Vec<String>,
    pub problems: Vec<String>,
    /// The generated mark, to compare across kits.
    #[serde(skip)]
    pub tile: Option<Tile>,
}

/// One kit of a group of marks that look the same.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Twin {
    pub repo: String,
    /// The kit directory inside the repo.
    pub kit: String,
}

/// Generated marks with the same letters and shape and a near hue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Collision {
    pub letters: String,
    pub shape: String,
    pub marks: Vec<Twin>,
    /// What to set in the `mark:` block of all but one, so that they differ.
    pub suggestion: String,
}

/// The marks of the report that look the same. Drawn marks are not compared: only the generated ones say their
/// letters and shape.
#[must_use]
pub fn collisions(items: &[RepoReport]) -> Vec<Collision> {
    let tiles: Vec<(Twin, &Tile)> = items
        .iter()
        .flat_map(|item| {
            item.kits.iter().filter_map(|kit| {
                let twin = Twin {
                    repo: item.repo.clone(),
                    kit: kit.path.clone(),
                };
                kit.tile.as_ref().map(|tile| (twin, tile))
            })
        })
        .collect();
    let alike = |first: &Tile, second: &Tile| {
        first.letters.to_uppercase() == second.letters.to_uppercase()
            && near_colours(&first.colour, &second.colour)
    };
    let mut grouped = vec![false; tiles.len()];
    let mut out = Vec::new();
    for (at, (twin, tile)) in tiles.iter().enumerate() {
        if grouped.get(at).copied().unwrap_or(true) {
            continue;
        }
        let mut marks = vec![twin.clone()];
        for (other_at, (other, other_tile)) in tiles.iter().enumerate().skip(at + 1) {
            if other_tile.shape == tile.shape && alike(tile, other_tile) {
                marks.push(other.clone());
                if let Some(seen) = grouped.get_mut(other_at) {
                    *seen = true;
                }
            }
        }
        if marks.len() < 2 {
            continue;
        }
        let free = shapes().into_iter().find(|shape| {
            !tiles
                .iter()
                .any(|(_, other)| other.shape == *shape && alike(tile, other))
        });
        out.push(Collision {
            letters: tile.letters.clone(),
            shape: tile.shape.name().to_owned(),
            marks,
            suggestion: free.map_or_else(
                || "other `letters`".to_owned(),
                |shape| format!("`shape: {}`", shape.name()),
            ),
        });
    }
    out
}

#[derive(Debug, Clone, Serialize)]
pub struct RepoReport {
    /// `owner/name`.
    pub repo: String,
    pub clone: Option<String>,
    pub web: bool,
    pub kits: Vec<KitReport>,
    #[serde(skip)]
    status: Status,
}

impl RepoReport {
    fn new(repo: String, clone: Option<String>, web: bool, kits: Vec<KitReport>) -> Self {
        let status = if clone.is_none() {
            Status::NotCloned
        } else if kits.is_empty() {
            Status::NoKit
        } else {
            [
                Status::Invalid,
                Status::Errors,
                Status::Warnings,
                Status::Ok,
            ]
            .into_iter()
            .find(|wanted| kits.iter().any(|kit| kit.status == *wanted))
            .unwrap_or(Status::Ok)
        };
        Self {
            repo,
            clone,
            web,
            kits,
            status,
        }
    }

    #[must_use]
    pub fn status(&self) -> Status {
        self.status
    }
}

/// The YAML files of a registry: a file as given, or `work.yaml`/`personal.yaml` of a directory.
///
/// # Errors
///
/// No such file in the directory or its `shared/`.
pub fn registry_files(registry: &Path) -> Result<Vec<PathBuf>, String> {
    if registry.is_file() {
        return Ok(vec![registry.to_path_buf()]);
    }
    for base in [registry.join("shared"), registry.to_path_buf()] {
        let found: Vec<PathBuf> = ["work.yaml", "personal.yaml"]
            .iter()
            .map(|name| base.join(name))
            .filter(|path| path.is_file())
            .collect();
        if !found.is_empty() {
            return Ok(found);
        }
    }
    Err(format!(
        "no work.yaml or personal.yaml in {} or {}",
        registry.display(),
        registry.join("shared").display()
    ))
}

/// `repos/` of the HQ checkout that holds the registry (the nearest ancestor with a `repos` directory).
#[must_use]
pub fn default_repos_root(registry: &Path) -> PathBuf {
    let resolved = fs::canonicalize(registry).unwrap_or_else(|_| registry.to_path_buf());
    for parent in resolved.ancestors().skip(1) {
        if parent.join("repos").is_dir() {
            return parent.join("repos");
        }
    }
    resolved
        .parent()
        .map_or_else(|| PathBuf::from("repos"), |parent| parent.join("repos"))
}

/// Python's `str()` of a YAML scalar, for a tag.
fn tag_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => "None".to_owned(),
        Value::Bool(true) => "True".to_owned(),
        Value::Bool(false) => "False".to_owned(),
        other => other.to_string(),
    }
}

/// `(owner/name, tags)` for every repo entry of the files.
///
/// # Errors
///
/// A file cannot be read or is not YAML.
pub fn read_registry(files: &[PathBuf]) -> Result<Vec<(String, Vec<String>)>, String> {
    let mut out = Vec::new();
    for file in files {
        let text =
            fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
        let document: Value = serde_saphyr::from_str(&text)
            .map_err(|error| format!("{}: {error}", file.display()))?;
        let Some(entries) = document.get("repos").and_then(Value::as_array) else {
            continue;
        };
        for entry in entries {
            let Some(name) = entry.get("url").and_then(Value::as_str).and_then(repo_name) else {
                continue;
            };
            let tags = match entry.get("tags") {
                Some(Value::Array(items)) => items.iter().map(tag_text).collect(),
                _ => Vec::new(),
            };
            out.push((name, tags));
        }
    }
    Ok(out)
}

/// Directories under `root` (bounded depth, no vendor or build directories), shallowest first.
fn walk(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![(root.to_path_buf(), 0_usize)];
    while let Some((current, depth)) = pending.pop() {
        found.push(current.clone());
        if depth >= MAX_DEPTH {
            continue;
        }
        let Ok(entries) = fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let is_dir = entry.file_type().is_ok_and(|kind| kind.is_dir());
            let name = entry.file_name();
            if is_dir && !SKIP_DIRS.contains(&name.to_string_lossy().as_ref()) {
                pending.push((entry.path(), depth + 1));
            }
        }
    }
    found.sort_by(|a, b| {
        a.components()
            .count()
            .cmp(&b.components().count())
            .then_with(|| a.to_string_lossy().cmp(&b.to_string_lossy()))
    });
    found
}

fn find_kits(clone: &Path) -> Vec<PathBuf> {
    walk(clone)
        .into_iter()
        .filter(|dir| dir.join(BRAND_FILE).is_file())
        .collect()
}

fn is_web(clone: &Path, tags: &[String]) -> bool {
    if tags.iter().any(|tag| WEB_TAGS.contains(&tag.as_str())) {
        return true;
    }
    walk(clone)
        .iter()
        .take(200)
        .any(|dir| dir.join("index.html").is_file() || dir.join("package.json").is_file())
}

/// The master forms and the generated files a kit of this profile should have.
fn must_haves(profile: Profile) -> (&'static [Form], &'static [&'static str]) {
    match profile {
        Profile::Web => (&[Form::Mark, Form::Maskable], &WEB_FILES),
        Profile::Cli | Profile::Library => (&[Form::Mark], &["favicon.svg", "tokens.css"]),
        Profile::Docs => (&[Form::Mark], &["favicon.svg", "favicon.ico", "tokens.css"]),
        Profile::Org => (
            &[Form::Mark, Form::CircleSafe],
            &[
                "favicon.svg",
                "png/avatar-1024.png",
                "banner.svg",
                "banner-dark.svg",
                "github/profile-header.md",
                "png/social-1280x640.png",
                "tokens.css",
            ],
        ),
    }
}

fn profile_name(profile: Profile) -> &'static str {
    match profile {
        Profile::Web => "web",
        Profile::Cli => "cli",
        Profile::Library => "library",
        Profile::Docs => "docs",
        Profile::Org => "org",
    }
}

fn form_name(form: Form) -> &'static str {
    match form {
        Form::Mark => "mark",
        Form::SmallMark => "small-mark",
        Form::CircleSafe => "circle-safe",
        Form::Still => "still",
        Form::Animated => "animated",
        Form::Maskable => "maskable",
        Form::Mono => "mono",
        Form::Favicon => "favicon",
        Form::Lockup => "lockup",
    }
}

/// `(errors, warnings)` of a kit: what `check` found.
pub type Counts<'a> = &'a dyn Fn(&Path) -> (usize, usize);

/// `(errors, warnings)` of `check` on a kit; one error when the check cannot run.
#[must_use]
pub fn check_counts(kit: &Path) -> (usize, usize) {
    crate::check::run_check(kit)
        .map_or((1, 0), |found| (found.error_count(), found.warning_count()))
}

fn inspect_kit(kit: &Path, clone: &Path, counts: Counts<'_>) -> KitReport {
    let relative = kit.strip_prefix(clone).unwrap_or(kit);
    let path = relative
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/");
    let mut result = KitReport {
        path: if path.is_empty() {
            ".".to_owned()
        } else {
            path
        },
        profile: None,
        status: Status::Ok,
        errors: 0,
        warnings: 0,
        missing_forms: Vec::new(),
        missing_files: Vec::new(),
        stale: Vec::new(),
        problems: Vec::new(),
        tile: None,
    };
    let brand = match load_brand(kit) {
        Ok(brand) => brand,
        Err(error) => {
            result.status = Status::Invalid;
            result.problems = error.problems;
            return result;
        }
    };
    (result.errors, result.warnings) = counts(kit);
    result.profile = Some(profile_name(brand.profile).to_owned());
    result.tile.clone_from(&brand.tile);
    let (forms, files) = must_haves(brand.profile);
    result.missing_forms = forms
        .iter()
        .filter(|form| !brand.assets.iter().any(|asset| asset.form == **form))
        .map(|form| form_name(*form).to_owned())
        .collect();
    result.missing_files = files
        .iter()
        .filter(|name| !kit.join(GENERATED_DIR).join(name).is_file())
        .map(|name| (*name).to_owned())
        .collect();
    // Text files only: PNG bytes depend on the resvg version, so they are never called stale here.
    match build::build(kit, &brand, true, false) {
        Ok(report) => {
            let mut stale = report.stale;
            stale.sort();
            result.stale = stale;
        }
        Err(error) => result.problems.push(error.to_string()),
    }
    // A problem here is a build that could not be planned.
    if result.errors > 0 || !result.problems.is_empty() {
        result.status = Status::Errors;
    } else if result.warnings > 0
        || !result.missing_forms.is_empty()
        || !result.missing_files.is_empty()
        || !result.stale.is_empty()
    {
        result.status = Status::Warnings;
    }
    result
}

/// The report of every repo of the registry.
///
/// # Errors
///
/// The registry cannot be found, read or parsed.
pub fn make_report(
    registry: &Path,
    repos_root: Option<&Path>,
    counts: Counts<'_>,
) -> Result<Vec<RepoReport>, String> {
    let root = repos_root.map_or_else(|| default_repos_root(registry), Path::to_path_buf);
    let mut out = Vec::new();
    for (name, tags) in read_registry(&registry_files(registry)?)? {
        let clone = root.join(&name);
        if !clone.is_dir() {
            let web = tags.iter().any(|tag| WEB_TAGS.contains(&tag.as_str()));
            out.push(RepoReport::new(name, None, web, Vec::new()));
            continue;
        }
        let kits = find_kits(&clone)
            .iter()
            .map(|kit| inspect_kit(kit, &clone, counts))
            .collect();
        let web = is_web(&clone, &tags);
        out.push(RepoReport::new(
            name,
            Some(clone.to_string_lossy().into_owned()),
            web,
            kits,
        ));
    }
    Ok(out)
}

#[derive(Debug, Serialize)]
pub struct Summary {
    pub repos: usize,
    pub cloned: usize,
    pub web_apps: usize,
    pub with_kit: usize,
    pub web_apps_with_kit: usize,
    pub clean: usize,
}

#[must_use]
pub fn summary(items: &[RepoReport]) -> Summary {
    let cloned: Vec<&RepoReport> = items.iter().filter(|item| item.clone.is_some()).collect();
    Summary {
        repos: items.len(),
        cloned: cloned.len(),
        web_apps: cloned.iter().filter(|item| item.web).count(),
        with_kit: cloned.iter().filter(|item| !item.kits.is_empty()).count(),
        web_apps_with_kit: cloned
            .iter()
            .filter(|item| item.web && !item.kits.is_empty())
            .count(),
        clean: cloned
            .iter()
            .filter(|item| item.status == Status::Ok)
            .count(),
    }
}

#[derive(Serialize)]
struct RepoJson<'a> {
    #[serde(flatten)]
    repo: &'a RepoReport,
    status: Status,
}

#[derive(Serialize)]
struct Document<'a> {
    schema_version: u32,
    summary: Summary,
    repos: Vec<RepoJson<'a>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    collisions: Vec<Collision>,
}

/// The `--json` text (no trailing newline).
///
/// # Errors
///
/// Never in practice; the document is plain data.
pub fn to_json(items: &[RepoReport], schema_version: u32) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(&Document {
        schema_version,
        summary: summary(items),
        repos: items
            .iter()
            .map(|repo| RepoJson {
                repo,
                status: repo.status,
            })
            .collect(),
        collisions: collisions(items),
    })
}

/// The text report (no trailing newline).
#[must_use]
pub fn to_text(items: &[RepoReport]) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut sorted: Vec<&RepoReport> = items.iter().collect();
    sorted.sort_by(|a, b| {
        (a.status != Status::Ok, a.status.as_str(), &a.repo).cmp(&(
            b.status != Status::Ok,
            b.status.as_str(),
            &b.repo,
        ))
    });
    for item in sorted {
        if item.kits.is_empty() {
            let web = if item.web { " (web app)" } else { "" };
            lines.push(format!("{}: {}{web}", item.repo, item.status));
            continue;
        }
        for kit in &item.kits {
            let profile = kit.profile.as_deref().unwrap_or("-");
            lines.push(format!(
                "{}: {} (kit {}, profile {profile}, {} errors, {} warnings)",
                item.repo, kit.status, kit.path, kit.errors, kit.warnings
            ));
            lines.extend(
                kit.problems
                    .iter()
                    .map(|problem| format!("    problem: {problem}")),
            );
            if !kit.missing_forms.is_empty() {
                lines.push(format!(
                    "    missing forms: {}",
                    kit.missing_forms.join(", ")
                ));
            }
            if !kit.missing_files.is_empty() {
                lines.push(format!(
                    "    missing files: {}",
                    kit.missing_files.join(", ")
                ));
            }
            if !kit.stale.is_empty() {
                lines.push(format!("    stale: {}", kit.stale.join(", ")));
            }
        }
    }
    for twins in collisions(items) {
        let marks: Vec<String> = twins
            .marks
            .iter()
            .map(|mark| format!("{} (kit {})", mark.repo, mark.kit))
            .collect();
        lines.push(format!(
            "marks that look the same ({}, {}): {}; free: set {} in all but one",
            twins.letters,
            twins.shape,
            marks.join(", "),
            twins.suggestion
        ));
    }
    let s = summary(items);
    lines.push(format!(
        "{} repos, {} cloned, {} web apps, {} with a kit ({} of the web apps), {} clean",
        s.repos, s.cloned, s.web_apps, s.with_kit, s.web_apps_with_kit, s.clean
    ));
    lines.join("\n")
}
