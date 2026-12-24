//! `brandforge book --folio DIR`: the brand book as a folio fragment pair (manifest `folio_fragment: 1`).
//!
//! Port of `src/brandforge/folio.py`. folio includes `<id>.fragment.html` into an overview tab with
//! `- include: {id: brand}`. Its rules: no document parts, no script, iframe, object, embed, base, meta or link, no
//! `on*` attribute; every id starts with `<id>-`; in-fragment links resolve; the listed sections are `<section id>`
//! elements; headings start at `heading_base` (3, the tab holds the h2). The CSS goes to `<id>.tokens.css` and the
//! fonts are listed by hash (folio writes one `@font-face` per file); the sources are listed by hash so folio reports
//! a stale fragment after an edit. Paths are relative to the page folder and may not leave it: a font outside it is
//! copied to `fonts/`, a source outside it is not listed (and a note says so).
//!
//! Python's pattern `<section id="…"><hN[^>]*>(.*?)</hN>` needs a back-reference, which the `regex` crate lacks; the
//! closing tag is looked up by hand (the same text matches). So is `<span data-lang="X" lang="X">`.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use indexmap::IndexMap;
use regex::Regex;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crate::build::VERSION;
use crate::fonts::{font_files, locate, resolve};
use crate::load::BRAND_FILE;
use crate::model::{Brand, FontStyle, Weight};
use crate::preview::{Page, RenderError, fragment_parts};
use crate::preview_text::ui;
use crate::text::{py_repr, split_words};

pub const FRAGMENT_VERSION: u32 = 1;
pub const HEADING_BASE: u32 = 3;
pub const FONT_DIR: &str = "fonts";

static ID: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9]+(?:-[a-z0-9]+)*\n?$").ok());
static FAMILY: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"^[\w -]+\n?$").ok());
static SPAN_OPEN: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r#"<span data-lang="([^"]+)" lang="([^"]+)">"#).ok());
static TAG: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"<[^>]+>").ok());

/// The files to write, relative to the page folder, and notes for the user.
#[derive(Debug, Default)]
pub struct FolioOutput {
    pub files: IndexMap<String, Vec<u8>>,
    pub notes: Vec<String>,
}

fn sha256(data: &[u8]) -> String {
    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(data) {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// `path` relative to `out` with forward slashes, or `None` when it is not inside `out`.
fn rel_to(path: &Path, out: &Path) -> Option<String> {
    let resolved = resolve(path);
    let root = resolve(out);
    let inside = resolved.strip_prefix(&root).ok()?;
    Some(
        inside
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/"),
    )
}

/// `html.unescape` for what `html.escape` writes.
fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&amp;", "&")
}

fn plain(html: &str) -> String {
    let stripped = match TAG.as_ref() {
        Some(tag) => tag.replace_all(html, "").into_owned(),
        None => html.to_owned(),
    };
    split_words(&unescape(&stripped))
        .collect::<Vec<_>>()
        .join(" ")
}

/// `(language, text)` of every `<span data-lang="X" lang="X">…</span>` of `html`.
fn spans_of(html: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Some(open) = SPAN_OPEN.as_ref() else {
        return out;
    };
    let mut at = 0;
    while let Some(found) = open.captures_at(html, at) {
        let (Some(whole), Some(code), Some(lang)) = (found.get(0), found.get(1), found.get(2))
        else {
            break;
        };
        if code.as_str() != lang.as_str() {
            at = whole.start() + 1;
            continue;
        }
        let Some(close) = html[whole.end()..].find("</span>") else {
            at = whole.start() + 1;
            continue;
        };
        let text_end = whole.end() + close;
        out.push((
            code.as_str().to_owned(),
            html[whole.end()..text_end].to_owned(),
        ));
        at = text_end + "</span>".len();
    }
    out
}

/// Every `<section id="<id>-…">` that opens with a heading: id, title per language, level.
fn sections_of(html: &str, frag_id: &str, codes: &[&str]) -> Vec<Value> {
    let pattern = format!(
        r#"<section id="({}-[^"]+)"><h([1-6])[^>]*>"#,
        regex::escape(frag_id)
    );
    let Ok(open) = Regex::new(&pattern) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(found) = open.captures_at(html, at) {
        let (Some(whole), Some(id), Some(level)) = (found.get(0), found.get(1), found.get(2))
        else {
            break;
        };
        let closing = format!("</h{}>", level.as_str());
        let Some(close) = html[whole.end()..].find(&closing) else {
            at = whole.start() + 1;
            continue;
        };
        let text_end = whole.end() + close;
        let heading = &html[whole.end()..text_end];
        let spans = spans_of(heading);
        let plain_title = plain(heading);
        let mut title = Map::new();
        for code in codes {
            let own = spans
                .iter()
                .rev()
                .find(|(span_code, _)| span_code == code)
                .map(|(_, text)| plain(text))
                .filter(|text| !text.is_empty());
            title.insert(
                (*code).to_owned(),
                Value::String(own.unwrap_or_else(|| plain_title.clone())),
            );
        }
        let mut entry = Map::new();
        entry.insert("id".to_owned(), Value::String(id.as_str().to_owned()));
        entry.insert("title".to_owned(), Value::Object(title));
        entry.insert(
            "level".to_owned(),
            Value::from(level.as_str().parse::<u32>().unwrap_or(0)),
        );
        out.push(Value::Object(entry));
        at = text_end + closing.len();
    }
    out
}

/// folio's `sections:` include copies single `<section id>` elements without the outer one, so each carries the scope
/// class of the CSS too.
fn scope_sections(html: &str, frag_id: &str) -> String {
    html.replace(
        &format!("<section id=\"{frag_id}-"),
        &format!("<section class=\"bk-book\" id=\"{frag_id}-"),
    )
}

/// The kit files the book reads: brand.yaml, the masters, the book section files and the fonts.
fn source_paths(kit: &Path, brand: &Brand) -> Vec<PathBuf> {
    let mut rels: Vec<&str> = vec![BRAND_FILE];
    for asset in &brand.assets {
        // A generated mark comes from brand.yaml alone.
        if !brand.made.contains_key(&asset.path) {
            rels.push(&asset.path);
        }
        if let Some(dark) = asset.dark_path.as_deref().filter(|path| !path.is_empty()) {
            rels.push(dark);
        }
    }
    for section in &brand.book.sections {
        rels.extend(section.files.values().map(String::as_str));
    }
    rels.extend(font_files(brand).map(|(_, _, file)| file.path.as_str()));
    let mut seen = BTreeSet::new();
    let mut paths = Vec::new();
    for rel in rels {
        if !seen.insert(rel) {
            continue;
        }
        if let Some(path) = locate(kit, rel, &brand.family_dirs).filter(|path| path.is_file()) {
            paths.push(path);
        }
    }
    paths
}

/// folio's `weight`: one number, or `"100 900"` for a variable font; `None` when folio would refuse it (a weight
/// outside 1..=1000 or a descending range).
fn folio_weight(weight: &Weight) -> Option<Value> {
    let number = |text: &str| text.parse::<u16>().ok().filter(|w| (1..=1000).contains(w));
    match weight {
        Weight::Number(one) => (1..=1000).contains(one).then(|| Value::from(*one)),
        Weight::Text(text) => match text.split_once(' ') {
            Some((from, to)) => {
                let (from, to) = (number(from)?, number(to)?);
                (from <= to).then(|| Value::String(format!("{from} {to}")))
            }
            None => number(text).map(Value::from),
        },
    }
}

fn fonts_of(
    kit: &Path,
    brand: &Brand,
    out: &Path,
    result: &mut FolioOutput,
) -> io::Result<Vec<Value>> {
    let mut fonts = Vec::new();
    let mut seen = BTreeSet::new();
    for (_, font, file) in font_files(brand) {
        let Some(path) = locate(kit, &file.path, &brand.family_dirs).filter(|path| path.is_file())
        else {
            continue;
        };
        let plain_family = FAMILY.as_ref().is_some_and(|re| re.is_match(&font.family));
        let Some(weight) = folio_weight(&file.weight).filter(|_| plain_family) else {
            result.notes.push(format!(
                "font {} not listed: folio takes a weight of 1 to 1000 (or an ascending range) and a plain family name",
                file.path
            ));
            continue;
        };
        let data = fs::read(&path)?;
        let digest = sha256(&data);
        if !seen.insert(digest.clone()) {
            continue;
        }
        let rel = if let Some(rel) = rel_to(&path, out) {
            rel
        } else {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let rel = format!("{FONT_DIR}/{name}");
            if result.files.contains_key(&rel) {
                result.notes.push(format!(
                    "font {} not listed: {rel} is taken by another font",
                    file.path
                ));
                continue;
            }
            result.files.insert(rel.clone(), data);
            rel
        };
        let mut entry = Map::new();
        entry.insert("family".to_owned(), Value::String(font.family.clone()));
        entry.insert("weight".to_owned(), weight);
        if file.style != FontStyle::Normal {
            entry.insert("style".to_owned(), Value::String("italic".to_owned()));
        }
        entry.insert("file".to_owned(), Value::String(rel));
        entry.insert("sha256".to_owned(), Value::String(digest));
        if let Some(range) = file
            .unicode_range
            .as_ref()
            .filter(|range| !range.is_empty())
        {
            entry.insert("unicode_range".to_owned(), Value::String(range.clone()));
        }
        fonts.push(Value::Object(entry));
    }
    Ok(fonts)
}

/// The fragment pair, its tokens CSS and any copied fonts for the page folder `out`. Reads, writes nothing.
///
/// # Errors
///
/// A fragment id that is not lower-case letters, digits and single dashes (usage), or a kit that cannot be rendered.
pub fn render_folio(
    kit: &Path,
    brand: &Brand,
    out: &Path,
    frag_id: &str,
) -> Result<FolioOutput, RenderError> {
    if !ID.as_ref().is_some_and(|re| re.is_match(frag_id)) {
        return Err(RenderError::Usage(format!(
            "fragment id {} must be lower-case letters, digits and single dashes",
            py_repr(frag_id)
        )));
    }
    let io_error =
        |error: io::Error| RenderError::Build(crate::build::BuildError(error.to_string()));
    let mut result = FolioOutput::default();
    let mut page = Page::new(brand, &format!("{frag_id}-"));
    page.scripted = false;
    page.embed_fonts = false;
    // The overview document has no "Files" section (R-2611242022-878b).
    page.files_section = false;
    let (inner, style) = fragment_parts(kit, &page, "lang", "data-theme", HEADING_BASE - 2)?;
    let html = format!(
        "<section class=\"bk-book\" id=\"{frag_id}-book\" aria-labelledby=\"{frag_id}-title\">{inner}</section>\n"
    );
    let tokens = format!("{frag_id}.tokens.css");
    let mut sources = Vec::new();
    let mut outside = 0_usize;
    for path in source_paths(kit, brand) {
        let Some(rel) = rel_to(&path, out) else {
            outside += 1;
            continue;
        };
        let mut entry = Map::new();
        entry.insert("path".to_owned(), Value::String(rel));
        entry.insert(
            "sha256".to_owned(),
            Value::String(sha256(&fs::read(&path).map_err(io_error)?)),
        );
        sources.push(Value::Object(entry));
    }
    if outside > 0 {
        result.notes.push(format!(
            "{outside} source file(s) outside {} are not listed: folio cannot report the fragment stale after they change (put the page folder above the kit)",
            out.display()
        ));
    }
    let fonts = fonts_of(kit, brand, out, &mut result).map_err(io_error)?;
    let codes: Vec<&str> = brand.languages.iter().map(|l| l.code.as_str()).collect();
    let mut generator = Map::new();
    generator.insert("name".to_owned(), Value::String("brandforge".to_owned()));
    generator.insert("version".to_owned(), Value::String(VERSION.to_owned()));
    let mut titles = Map::new();
    for code in &codes {
        let name = brand.name.get(*code).map_or("", String::as_str);
        titles.insert(
            (*code).to_owned(),
            Value::String(format!(
                "{name} · {}",
                ui(code, "page_title").unwrap_or_default()
            )),
        );
    }
    let mut manifest = Map::new();
    manifest.insert("folio_fragment".to_owned(), Value::from(FRAGMENT_VERSION));
    manifest.insert("id".to_owned(), Value::String(frag_id.to_owned()));
    manifest.insert("generator".to_owned(), Value::Object(generator));
    manifest.insert(
        "languages".to_owned(),
        Value::Array(
            codes
                .iter()
                .map(|code| Value::String((*code).to_owned()))
                .collect(),
        ),
    );
    manifest.insert("title".to_owned(), Value::Object(titles));
    manifest.insert(
        "lang_attr".to_owned(),
        Value::String("data-lang".to_owned()),
    );
    manifest.insert(
        "theme_attr".to_owned(),
        Value::String("data-theme".to_owned()),
    );
    manifest.insert("heading_base".to_owned(), Value::from(HEADING_BASE));
    manifest.insert(
        "sections".to_owned(),
        Value::Array(sections_of(&html, frag_id, &codes)),
    );
    manifest.insert("tokens_css".to_owned(), Value::String(tokens.clone()));
    manifest.insert("fonts".to_owned(), Value::Array(fonts));
    manifest.insert("sources".to_owned(), Value::Array(sources));
    let json = serde_json::to_string_pretty(&Value::Object(manifest))
        .map_err(|error| RenderError::Build(crate::build::BuildError(error.to_string())))?;
    // After `sections_of`, which reads the tags as they were.
    result.files.insert(
        format!("{frag_id}.fragment.html"),
        scope_sections(&html, frag_id).into_bytes(),
    );
    result.files.insert(
        format!("{frag_id}.fragment.json"),
        format!("{json}\n").into_bytes(),
    );
    result
        .files
        .insert(tokens, format!("{style}\n").into_bytes());
    Ok(result)
}

/// Write the files whose bytes changed; returns the written paths (relative).
///
/// # Errors
///
/// A folder or file that cannot be written.
pub fn write_folio(result: &FolioOutput, out: &Path) -> io::Result<Vec<String>> {
    let mut written = Vec::new();
    let mut names: Vec<&String> = result.files.keys().collect();
    names.sort();
    for rel in names {
        let data = &result.files[rel];
        let target = out.join(rel);
        if target.is_file() && fs::read(&target)? == *data {
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&target, data)?;
        written.push(rel.clone());
    }
    Ok(written)
}

/// `html.escape` is the escaping the fragment text goes through; kept in step with [`unescape`].
#[cfg(test)]
mod tests {
    use super::unescape;
    use crate::banner::html_escape;

    #[test]
    fn unescape_undoes_escape() {
        let text = r#"a & b < c > "d" 'e'"#;
        assert_eq!(unescape(&html_escape(text)), text);
    }
}
