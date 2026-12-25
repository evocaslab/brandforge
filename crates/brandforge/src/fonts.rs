//! Self-hosted brand fonts: the `@font-face` rules, file lookup, `unicode-range` parsing and glyph coverage.
//!
//! Port of `src/brandforge/fonts.py`. Font paths in brand.yaml are relative to the kit, and `tokens.css` lives in
//! `<kit>/generated/`; the preview embeds the same files as base64 `data:` URIs instead.
//!
//! Differences from Python, none of which a kit that passes `check` can show: `parse_ranges` accepts only plain hex
//! digits (Python's `int(x, 16)` also takes `0x`, `_` and signs), and `locate` resolves symlinks of the part of the
//! path that exists, then normalises the rest lexically (Python's non-strict `Path.resolve`).

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Component, Path, PathBuf};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use crate::glyphs::{self, FontError};
use crate::model::{Brand, Font, FontFile, FontStyle, Weight};

/// The Ukrainian alphabet in capitals (ґ є і ї included).
pub const UKRAINIAN_UPPER: &str = "АБВГҐДЕЄЖЗИІЇЙКЛМНОПРСТУФХЦЧШЩЬЮЯ";
/// What a font must cover when the kit names nothing: basic Latin letters, the Ukrainian alphabet in both cases and
/// the typographic apostrophe.
pub const DEFAULT_REQUIRED_CHARS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz\
     АБВГҐДЕЄЖЗИІЇЙКЛМНОПРСТУФХЦЧШЩЬЮЯабвгґдеєжзиіїйклмнопрстуфхцчшщьюя’";
const MAX_CODEPOINT: u32 = 0x0010_FFFF;

/// Every declared file with its family name and family.
pub fn font_files(brand: &Brand) -> impl Iterator<Item = (&str, &Font, &FontFile)> {
    brand.fonts.iter().flat_map(|(name, font)| {
        font.files
            .iter()
            .map(move |file| (name.as_str(), font, file))
    })
}

/// `Path.resolve()` without the requirement that the path exists.
pub(crate) fn resolve(path: &Path) -> PathBuf {
    if let Ok(found) = fs::canonicalize(path) {
        return found;
    }
    let mut tail = Vec::new();
    // A relative path is anchored first: popping it down to nothing would leave the answer relative.
    let mut head = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    while fs::canonicalize(&head).is_err() {
        let Some(name) = head.file_name().map(std::ffi::OsStr::to_os_string) else {
            break;
        };
        tail.push(name);
        if !head.pop() {
            break;
        }
    }
    let mut out = fs::canonicalize(&head).unwrap_or(head);
    for name in tail.into_iter().rev() {
        if name == ".." {
            out.pop();
        } else if name != "." {
            out.push(name);
        }
    }
    out
}

/// The file inside the kit or one of its family directories (`extends:`), or `None` when the path leaves them.
#[must_use]
pub fn locate(kit: &Path, rel: &str, family_dirs: &[String]) -> Option<PathBuf> {
    // The kit is resolved first: `..` steps out of `.` only from its real path.
    let real_kit = resolve(kit);
    let joined = if rel.starts_with('/') {
        PathBuf::from(rel)
    } else {
        real_kit.join(rel)
    };
    // `..` of `rel` is folded before resolving, as `Path.resolve` does for a missing tail.
    let mut folded = PathBuf::new();
    for part in joined.components() {
        match part {
            Component::ParentDir => {
                folded.pop();
            }
            Component::CurDir => {}
            other => folded.push(other),
        }
    }
    let target = resolve(&folded);
    std::iter::once(real_kit.clone())
        .chain(family_dirs.iter().map(|dir| real_kit.join(dir)))
        .any(|base| target.starts_with(resolve(&base)))
        .then_some(target)
}

/// A file as a `data:` URI.
///
/// # Errors
///
/// The file cannot be read.
pub fn data_uri(path: &Path) -> std::io::Result<String> {
    Ok(format!(
        "data:font/woff2;base64,{}",
        STANDARD.encode(fs::read(path)?)
    ))
}

/// (number of declared files that exist, their total size in bytes).
#[must_use]
pub fn embedded_size(kit: &Path, brand: &Brand) -> (usize, u64) {
    let mut count = 0;
    let mut total = 0;
    for (_, _, file) in font_files(brand) {
        let Some(path) = locate(kit, &file.path, &brand.family_dirs) else {
            continue;
        };
        if let Ok(meta) = fs::metadata(&path)
            && meta.is_file()
        {
            count += 1;
            total += meta.len();
        }
    }
    (count, total)
}

/// `2 files, 12.3 KB` (one decimal, halves to even as Python's `:.1f`).
#[must_use]
pub fn size_text(count: usize, size: u64) -> String {
    let plural = if count == 1 { "" } else { "s" };
    // Whole KiB plus the 10-bit remainder: exact in an `f64`, so the rounding is the one of `size / 1024`.
    let whole = f64::from(u32::try_from(size >> 10).unwrap_or(u32::MAX));
    let rest = f64::from(u32::try_from(size & 1023).unwrap_or(0));
    format!("{count} file{plural}, {:.1} KB", whole + rest / 1024.0)
}

/// A CSS `unicode-range` value as inclusive code point ranges (`U+4??` wildcards included).
///
/// # Errors
///
/// An item is not a hex number, a hex range or a wildcard.
pub fn parse_ranges(spec: &str) -> Result<Vec<(u32, u32)>, FontError> {
    let bad = |item: &str| FontError(format!("bad unicode-range item {item:?}"));
    let hex =
        |digits: &str, item: &str| u32::from_str_radix(digits.trim(), 16).map_err(|_| bad(item));
    let mut ranges = Vec::new();
    for item in spec.split(',') {
        let body: String = item.trim().chars().skip(2).collect();
        if body.contains('?') {
            ranges.push((
                hex(&body.replace('?', "0"), item)?,
                hex(&body.replace('?', "F"), item)?,
            ));
        } else if let Some((low, high)) = body.split_once('-') {
            ranges.push((hex(low, item)?, hex(high, item)?));
        } else {
            let one = hex(&body, item)?;
            ranges.push((one, one));
        }
    }
    Ok(ranges)
}

/// The characters a font must cover: its own `required_chars`, else the kit's, else the default.
#[must_use]
pub fn required_for<'a>(brand: &'a Brand, font: &'a Font) -> &'a str {
    [
        font.required_chars.as_deref(),
        brand.required_chars.as_deref(),
    ]
    .into_iter()
    .flatten()
    .find(|chars| !chars.is_empty())
    .unwrap_or(DEFAULT_REQUIRED_CHARS)
}

/// The characters of `chars` (limited to the file's `unicode-range` when it has one) that its cmap lacks.
///
/// # Errors
///
/// The file cannot be read or is not a font, or `unicode_range` does not parse.
pub fn missing_chars(
    path: &Path,
    chars: &str,
    unicode_range: Option<&str>,
) -> Result<String, FontError> {
    let ranges = match unicode_range {
        Some(spec) if !spec.is_empty() => parse_ranges(spec)?,
        _ => vec![(0, MAX_CODEPOINT)],
    };
    let bytes = fs::read(path)
        .map_err(|error| FontError(format!("cannot read {}: {error}", path.display())))?;
    let cmap: HashMap<u32, u32> = glyphs::best_cmap_of(&bytes)?;
    let mut seen = BTreeSet::new();
    let mut out = String::new();
    for ch in chars.chars() {
        if !seen.insert(ch) {
            continue;
        }
        let code = u32::from(ch);
        if ranges
            .iter()
            .any(|&(low, high)| low <= code && code <= high)
            && !cmap.contains_key(&code)
        {
            out.push(ch);
        }
    }
    Ok(out)
}

/// Whether the family's license starts with `OFL` or `SIL OFL` (any case, leading space allowed).
#[must_use]
pub fn is_ofl(font: &Font) -> bool {
    let Some(license) = font.license.as_deref() else {
        return false;
    };
    let lower = license.to_lowercase();
    let rest = lower.trim_start();
    let rest = match rest.strip_prefix("sil") {
        Some(after) if after.starts_with(['-', ' ']) => after.trim_start_matches(['-', ' ']),
        _ => rest,
    };
    rest.starts_with("ofl")
}

fn css_string(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Url of the file seen from `<kit>/generated/`.
#[must_use]
pub fn face_url(file: &FontFile) -> String {
    format!("../{}", file.path.replace('\\', "/"))
}

/// The `@font-face` rule of one file, loaded from `src`.
#[must_use]
pub fn font_face(font: &Font, file: &FontFile, src: &str) -> String {
    let style = match file.style {
        FontStyle::Normal => "normal",
        FontStyle::Italic => "italic",
    };
    let weight = match &file.weight {
        Weight::Number(number) => number.to_string(),
        Weight::Text(text) => text.clone(),
    };
    let range = file
        .unicode_range
        .as_ref()
        .map(|range| format!("  unicode-range: {range};\n"))
        .unwrap_or_default();
    format!(
        "@font-face {{\n  font-family: {};\n  font-style: {style};\n  font-weight: {weight};\n  \
         font-display: swap;\n  src: url({}) format(\"woff2\");\n{range}}}",
        css_string(&font.family),
        css_string(src),
    )
}

/// One rule per declared file; `src_of` returns its url, or `None` to skip the file.
#[must_use]
pub fn font_faces(brand: &Brand, src_of: impl Fn(&FontFile) -> Option<String>) -> Vec<String> {
    brand
        .fonts
        .values()
        .flat_map(|font| font.files.iter().map(move |file| (font, file)))
        .filter_map(|(font, file)| src_of(file).map(|src| font_face(font, file, &src)))
        .collect()
}
