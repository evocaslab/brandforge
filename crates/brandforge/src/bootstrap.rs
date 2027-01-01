//! `brandforge init --from DIR`: start a kit from the brand assets an app already has.
//!
//! Port of `src/brandforge/bootstrap.py`. It scans the usual public/static folders for SVG marks, a web manifest and
//! `index.html`, copies the SVGs into `brand/masters/`, and writes the sample `brand.yaml` with the guessed name and
//! colours. Every guess is returned as a line.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use regex::Regex;
use serde_json::Value;

use crate::load::{BRAND_FILE, KIT_DIR};
use crate::scaffold::{ScaffoldError, init_kit, join, write_file};
use crate::text::py_repr;

const SCAN_DIRS: [&str; 7] = [
    "public",
    "static",
    "assets",
    "src/assets",
    "web",
    "app",
    "site",
];
const SKIP: [&str; 7] = [
    "node_modules",
    ".git",
    ".venv",
    "target",
    "dist",
    "build",
    ".worktrees",
];
const MAX_SVG_BYTES: u64 = 64_000;
/// `*.svg`, `*/*.svg` and `*/*/*.svg` below a scan folder.
const SCAN_DEPTH: usize = 3;
const SAMPLE_PRIMARY: [&str; 2] = ["#0F766E", "#5EEAD4"];
const SAMPLE_PAPER: [&str; 2] = ["#FFFFFF", "#0B1F1E"];
const NEUTRAL: [&str; 4] = ["#000000", "#ffffff", "#000", "#fff"];
const SLOT_NAMES: [(&str, &[&str]); 4] = [
    ("small-mark", &["favicon", "icon-small"]),
    ("mark", &["logo", "mark", "icon", "brand"]),
    ("maskable", &["maskable"]),
    ("circle-safe", &["avatar", "circle"]),
];
const RECOLOURED: [&str; 6] = [
    "maskable",
    "circle-safe",
    "small-mark",
    "mark",
    "still",
    "animated",
];
const HEX: &str = r"#(?:[0-9a-fA-F]{6}|[0-9a-fA-F]{3})\b";
const HEX_ONLY: &str = r"^#(?:[0-9a-fA-F]{6}|[0-9a-fA-F]{3})$";
const TITLE: &str = r"(?i)<title[^>]*>([^<]+)</title>";
const THEME: &str =
    r#"(?i)<meta[^>]+name=["']theme-color["'][^>]+content=["'](#[0-9a-fA-F]{3,6})["']"#;

/// What `init --from` wrote and what it guessed.
#[derive(Debug, Default)]
pub struct Guess {
    pub written: Vec<PathBuf>,
    pub notes: Vec<String>,
}

fn failed(path: &Path) -> impl Fn(std::io::Error) -> ScaffoldError {
    move |error| ScaffoldError::Io(path.to_path_buf(), error)
}

fn read(path: &Path) -> Result<String, ScaffoldError> {
    fs::read_to_string(path).map_err(failed(path))
}

/// The patterns are constants; `tests::patterns_compile` pins that each one builds.
fn regex(pattern: &str) -> Option<Regex> {
    Regex::new(pattern).ok()
}

fn capture(pattern: &str, text: &str) -> Option<String> {
    let found = regex(pattern)?.captures(text)?;
    found.get(1).map(|part| part.as_str().to_owned())
}

fn is_hex(colour: &str) -> bool {
    regex(HEX_ONLY).is_some_and(|pattern| pattern.is_match(colour))
}

fn walk(folder: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if SKIP
            .iter()
            .chain([&KIT_DIR])
            .any(|skip| name.to_str() == Some(*skip))
        {
            continue;
        }
        let path = entry.path();
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if meta.is_dir() {
            if depth > 1 {
                walk(&path, depth - 1, found);
            }
        } else if path.extension().is_some_and(|ext| ext == "svg")
            && (1..=MAX_SVG_BYTES).contains(&meta.len())
        {
            found.push(path);
        }
    }
}

/// SVG files in the scan folders, the shallowest first, skipping vendor folders.
fn candidates(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for name in SCAN_DIRS {
        walk(&root.join(name), SCAN_DEPTH, &mut found);
    }
    found.sort_by_cached_key(|path| {
        (
            path.components().count(),
            path.to_string_lossy().into_owned(),
        )
    });
    found.dedup();
    found
}

fn pick<'a>(files: &'a [PathBuf], words: &[&str]) -> Option<&'a PathBuf> {
    words.iter().find_map(|word| {
        files.iter().find(|path| {
            path.file_stem()
                .is_some_and(|stem| stem.to_string_lossy().to_lowercase().contains(word))
        })
    })
}

fn first(root: &Path, names: &[&str]) -> Option<PathBuf> {
    let bases = std::iter::once("")
        .chain(SCAN_DIRS)
        .chain(["web/public", "app/public"]);
    let direct = bases
        .flat_map(|base| names.iter().map(move |name| root.join(base).join(name)))
        .find(|path| path.is_file());
    if direct.is_some() {
        return direct;
    }
    let mut nested: Vec<PathBuf> = fs::read_dir(root.join("web"))
        .ok()?
        .flatten()
        .map(|entry| entry.path().join("public"))
        .filter(|path| path.exists())
        .collect();
    nested.sort();
    nested
        .iter()
        .flat_map(|sub| names.iter().map(move |name| sub.join(name)))
        .find(|path| path.is_file())
}

/// The manifest's non-empty text values.
fn manifest(root: &Path) -> IndexMap<String, String> {
    let names = ["manifest.json", "site.webmanifest", "manifest.webmanifest"];
    let value: Option<Value> = first(root, &names)
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str(&text).ok());
    let Some(Value::Object(map)) = value else {
        return IndexMap::new();
    };
    map.into_iter()
        .filter_map(|(key, value)| match value {
            Value::String(text) if !text.is_empty() => Some((key, text)),
            _ => None,
        })
        .collect()
}

/// The title and the theme colour of `index.html`.
fn html_hints(root: &Path) -> Result<(Option<String>, Option<String>), ScaffoldError> {
    let Some(path) = first(root, &["index.html"]) else {
        return Ok((None, None));
    };
    let bytes = fs::read(&path).map_err(failed(&path))?;
    let text = String::from_utf8_lossy(&bytes);
    let title = capture(TITLE, &text).map(|title| title.trim().to_owned());
    Ok((title, capture(THEME, &text)))
}

fn full(colour: &str) -> String {
    let value = colour.to_uppercase();
    if value.len() != 4 {
        return value;
    }
    let doubled: String = value.chars().skip(1).flat_map(|c| [c, c]).collect();
    format!("#{doubled}")
}

fn channels(colour: &str, change: impl Fn(f64) -> f64) -> String {
    let value = full(colour);
    let mut out = String::from("#");
    for at in [1, 3, 5] {
        let channel = value
            .get(at..at + 2)
            .and_then(|pair| u8::from_str_radix(pair, 16).ok())
            .unwrap_or_default();
        // Half to even, as Python's `round`.
        let mixed = change(f64::from(channel)).round_ties_even();
        let byte: u8 = format!("{mixed:.0}").parse().unwrap_or_default();
        // Writing to a String cannot fail.
        let _ = write!(out, "{byte:02X}");
    }
    out
}

/// Mix a colour towards white: a dark-mode counterpart that stays recognisable.
#[must_use]
pub fn lighten(colour: &str, amount: f64) -> String {
    channels(colour, |c| c + (255.0 - c) * amount)
}

/// Mix a colour towards black.
#[must_use]
pub fn darken(colour: &str, amount: f64) -> String {
    channels(colour, |c| c * (1.0 - amount))
}

/// The most used colour of an SVG that is not black or white.
fn dominant(svg: &str) -> Option<String> {
    let mut counts: IndexMap<String, usize> = IndexMap::new();
    for found in regex(HEX)?.find_iter(svg) {
        let key = full(found.as_str());
        if !NEUTRAL.contains(&key.to_lowercase().as_str()) {
            *counts.entry(key).or_default() += 1;
        }
    }
    // The first of the most frequent: `max_by_key` would take the last.
    let top = counts.values().copied().max()?;
    counts
        .into_iter()
        .find_map(|(key, count)| (count == top).then_some(key))
}

fn slots(files: &[PathBuf]) -> Vec<(&'static str, &PathBuf)> {
    let mut found: Vec<(&'static str, &PathBuf)> = SLOT_NAMES
        .iter()
        .filter_map(|(slot, words)| pick(files, words).map(|path| (*slot, path)))
        .collect();
    let fallback = files
        .first()
        .filter(|_| !found.iter().any(|(slot, _)| *slot == "mark"));
    if let Some(path) = fallback {
        found.push(("mark", path));
    }
    found
}

/// Whether `name` reads as itself wherever the template writes the sample name without quotes.
fn is_plain(name: &str) -> bool {
    name.starts_with(char::is_alphabetic)
        && !name.ends_with(' ')
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || " .-_&'()+!".contains(c))
        && !["true", "false", "null", "yes", "no", "on", "off"]
            .iter()
            .any(|word| name.eq_ignore_ascii_case(word))
}

/// `text` (the sample brand.yaml) with `sample` replaced by `name`. A name YAML would read otherwise is quoted, or
/// only escaped where the template already has it inside double quotes (an odd number of them before it).
fn put_name(text: &str, sample: &str, name: &str) -> String {
    if is_plain(name) {
        return text.replace(sample, name);
    }
    // A JSON string is a YAML double-quoted one.
    let quoted = serde_json::Value::from(name).to_string();
    let escaped = quoted.get(1..quoted.len() - 1).unwrap_or_default();
    text.split('\n')
        .map(|line| {
            let mut parts = line.split(sample);
            let mut out = parts.next().unwrap_or_default().to_owned();
            let mut marks = out.matches('"').count();
            for part in parts {
                out.push_str(if marks % 2 == 1 { escaped } else { &quoted });
                out.push_str(part);
                marks += part.matches('"').count();
            }
            out
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The kit being filled and the SVGs chosen for its slots.
struct Draft<'a> {
    kit: PathBuf,
    slots: Vec<(&'static str, &'a PathBuf)>,
    notes: Vec<String>,
}

impl Draft<'_> {
    fn master(&self, slot: &str) -> PathBuf {
        self.kit.join("masters").join(format!("{slot}.svg"))
    }

    fn found(&self, slot: &str) -> bool {
        self.slots.iter().any(|(name, _)| *name == slot)
    }

    /// Copy the chosen SVGs into the masters; returns the text of the main mark.
    fn copy_masters(&mut self, source: &Path) -> Result<String, ScaffoldError> {
        let mut mark = String::new();
        for (slot, path) in &self.slots {
            let text = read(path)?;
            write_file(&self.master(slot), text.as_bytes())?;
            self.notes.push(format!(
                "{slot}: {} copied to masters/{slot}.svg",
                path.strip_prefix(source).unwrap_or(path).display()
            ));
            if *slot == "mark" {
                mark = text;
            }
        }
        for (slot, _) in SLOT_NAMES {
            if !self.found(slot) {
                self.notes.push(format!(
                    "{slot}: nothing found, the sample master stays (replace masters/{slot}.svg)"
                ));
            }
        }
        Ok(mark)
    }

    fn name(&mut self, text: String, name: Option<String>) -> String {
        let Some(name) = name else {
            self.notes
                .push("name: not found, the sample name stays".to_owned());
            return text;
        };
        self.notes.push(format!(
            "name: {} (replace the uk text if it differs)",
            py_repr(&name)
        ));
        let text = put_name(&text, "Example Co", &name);
        put_name(
            &text,
            "\u{41f}\u{440}\u{438}\u{43a}\u{43b}\u{430}\u{434} \u{41a}\u{43e}",
            &name,
        )
    }

    /// Set the primary colour in brand.yaml and in the sample masters that stayed.
    fn primary(
        &mut self,
        text: String,
        primary: Option<String>,
        from: &str,
    ) -> Result<String, ScaffoldError> {
        let Some(primary) = primary.filter(|colour| is_hex(colour)) else {
            self.notes
                .push("primary: not found, the sample colour stays".to_owned());
            return Ok(text);
        };
        let colour = full(&primary);
        let light = lighten(&primary, 0.6);
        for slot in RECOLOURED {
            if !self.found(slot) {
                let path = self.master(slot);
                let recoloured = read(&path)?.replace(SAMPLE_PRIMARY[0], &colour);
                write_file(&path, recoloured.as_bytes())?;
            }
        }
        self.notes.push(format!(
            "primary: {colour} from {from}; dark {light} derived"
        ));
        Ok(text
            .replace(SAMPLE_PRIMARY[0], &colour)
            .replace(SAMPLE_PRIMARY[1], &light))
    }

    fn paper(&mut self, text: String, paper: Option<&String>) -> String {
        let Some(paper) = paper.filter(|colour| is_hex(colour)) else {
            self.notes
                .push("paper: not found, the sample paper stays".to_owned());
            return text;
        };
        self.notes.push(format!(
            "paper: {} from manifest background_color; dark derived",
            full(paper)
        ));
        text.replacen(SAMPLE_PAPER[0], &full(paper), 1).replacen(
            SAMPLE_PAPER[1],
            &darken(paper, 0.9),
            1,
        )
    }
}

/// Create `<target>/brand/` from the sample, then replace what `source` can tell us.
///
/// # Errors
///
/// [`ScaffoldError`] when a kit is there and `force` is off, or a file cannot be read or written.
pub fn bootstrap(source: &Path, target: &Path, force: bool) -> Result<Guess, ScaffoldError> {
    let written = init_kit(target, force)?;
    let files = candidates(source);
    let mut draft = Draft {
        kit: join(target, KIT_DIR),
        slots: slots(&files),
        notes: Vec::new(),
    };
    let mark = draft.copy_masters(source)?;
    let manifest = manifest(source);
    let (title, theme) = html_hints(source)?;
    let name = manifest
        .get("name")
        .or_else(|| manifest.get("short_name"))
        .cloned()
        .or(title)
        .filter(|name| !name.is_empty());
    // A value that is no hex colour (a name, `rgb(..)`) leaves the next source its turn.
    let stated = manifest.get("theme_color").filter(|colour| is_hex(colour));
    let (primary, from) = if let Some(colour) = stated {
        (Some(colour.clone()), "manifest theme_color")
    } else if let Some(colour) = theme.filter(|colour| is_hex(colour)) {
        (Some(colour), "index.html theme-color")
    } else {
        (dominant(&mark), "dominant colour of the logo SVG")
    };
    let brand = draft.kit.join(BRAND_FILE);
    let text = read(&brand)?;
    let text = draft.name(text, name);
    let text = draft.primary(text, primary, from)?;
    let text = draft.paper(text, manifest.get("background_color"));
    write_file(&brand, text.as_bytes())?;
    draft.notes.push(
        "fonts, pairs, mission and vision are the sample's: review them, then `brandforge check`"
            .to_owned(),
    );
    Ok(Guess {
        written,
        notes: draft.notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        for pattern in [HEX, HEX_ONLY, TITLE, THEME] {
            assert!(regex(pattern).is_some(), "{pattern}");
        }
    }

    #[test]
    fn colour_helpers() {
        assert_eq!(lighten("#000000", 0.5), "#808080");
        assert_eq!(darken("#FFFFFF", 0.9), "#191919");
        assert_eq!(lighten("#f00", 0.6), "#FF9999");
    }
}
