//! `brandforge check`: validate brand.yaml, contrast, and every master asset. Pure: reads files, never writes.
//!
//! Port of `src/brandforge/check.py`. Findings come in the order Python makes them; their codes, severities, messages
//! and the `--json` shape are the same, and `tests/parity_check.rs` compares them with vectors the Python reference
//! made (`tests/check_cases.py`). Where Python would stop with a traceback (an unreadable master, path data it cannot
//! parse) [`run_check`] returns a [`CheckError`], which the command line prints before it exits 1.
//!
//! Known differences, each pinned by the parity test:
//!
//! - `font-unreadable`: the text in brackets is the Rust font reader's, not `fontTools`'.
//! - `svg-invalid`: the XML error text is expat's wording for the cases `svgtools::parse` can tell apart, else the
//!   `roxmltree` text (see `svgtools/xml.rs`).

use std::collections::{BTreeSet, HashSet};
use std::fmt::{self, Write as _};
use std::fs;
use std::path::Path;

use serde::Serialize;
use serde_json::{Value, json};

use crate::animation;
use crate::assets::{self, records_with};
use crate::banner;
use crate::booktext;
use crate::build::{self, GENERATED_DIR, dark_mapping, outlined_ids};
use crate::colour::{ContrastRow, Rgb, contrast_rows, cvd_rows, ratio};
use crate::devtab;
use crate::extension::toolbar_rows;
use crate::fonts::{is_ofl, locate, missing_chars, required_for};
use crate::legal::is_license_ref;
use crate::load::load_brand;
use crate::lockup;
use crate::mark_contrast;
use crate::model::{Asset, Brand, Font, Form};
use crate::svgtools::{
    self, Element, Piece, SAFE_TOLERANCE, is_animated, measure_extent, normalise_hex, scan_safety,
    tile_fill, view_box,
};
use crate::terminal::terminal_rows;
use crate::text::{py_float, py_repr, short_number};
use crate::tokens::is_generic;

/// The version of every `--json` output shape.
pub const JSON_SCHEMA_VERSION: u32 = 1;
/// Relative luminance that splits dark colours from light ones.
const MID_LUMINANCE: f64 = 0.18;
/// A smaller contrast between the two tile colours is only a shade change.
const LOOK_RATIO: f64 = 3.0;
const SQUARE_TOLERANCE: f64 = 0.01;
const WOFF2_MAGIC: &[u8] = b"wOF2";

/// Default safe-zone radius as a fraction of the viewBox width, by form. Maskable: platforms crop to a circle of
/// 40 % (W3C Web App Manifest); circle-safe: an avatar crop to the inscribed circle.
const fn safe_radius_of(form: Form) -> Option<f64> {
    match form {
        Form::Maskable => Some(0.4),
        Form::CircleSafe => Some(0.5),
        _ => None,
    }
}

const fn is_square_form(form: Form) -> bool {
    matches!(
        form,
        Form::Mark
            | Form::SmallMark
            | Form::CircleSafe
            | Form::Still
            | Form::Animated
            | Form::Maskable
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    /// What was not checked and why; `--strict` does not fail on it.
    Note,
}

impl Severity {
    /// `Severity.upper()` of the text output.
    #[must_use]
    pub const fn upper(self) -> &'static str {
        match self {
            Self::Error => "ERROR",
            Self::Warning => "WARNING",
            Self::Note => "NOTE",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub code: String,
    pub severity: Severity,
    pub message: String,
    #[serde(rename = "where")]
    pub place: String,
}

/// Everything `check` found, plus the contrast rows it measured.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub findings: Vec<Finding>,
    pub contrast: Vec<ContrastRow>,
}

impl Report {
    fn add(&mut self, code: &str, severity: Severity, message: impl Into<String>, place: &str) {
        self.findings.push(Finding {
            code: code.to_owned(),
            severity,
            message: message.into(),
            place: place.to_owned(),
        });
    }

    fn error(&mut self, code: &str, message: impl Into<String>, place: &str) {
        self.add(code, Severity::Error, message, place);
    }

    fn warning(&mut self, code: &str, message: impl Into<String>, place: &str) {
        self.add(code, Severity::Warning, message, place);
    }

    #[must_use]
    pub fn error_count(&self) -> usize {
        self.count(Severity::Error)
    }

    #[must_use]
    pub fn warning_count(&self) -> usize {
        self.count(Severity::Warning)
    }

    fn count(&self, severity: Severity) -> usize {
        self.findings
            .iter()
            .filter(|finding| finding.severity == severity)
            .count()
    }

    /// 0 ok, 1 an error (or, with `strict`, a warning).
    #[must_use]
    pub fn exit_code(&self, strict: bool) -> u8 {
        u8::from(self.error_count() > 0 || (strict && self.warning_count() > 0))
    }

    /// The report as `--json` prints it (Python's `json.dumps(indent=2, ensure_ascii=False)`).
    #[must_use]
    pub fn to_json(&self, strict: bool) -> String {
        let document = json!({
            "schema_version": JSON_SCHEMA_VERSION,
            "ok": self.exit_code(strict) == 0,
            "errors": self.error_count(),
            "warnings": self.warning_count(),
            "findings": self.findings,
            "contrast": self.contrast,
        });
        // A `Value` made from plain data always serializes.
        serde_json::to_string_pretty(&document).unwrap_or_default()
    }

    /// The text output: one line per finding, then the counts.
    #[must_use]
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for finding in &self.findings {
            let place = if finding.place.is_empty() {
                String::new()
            } else {
                format!(" [{}]", finding.place)
            };
            let _ = writeln!(
                out,
                "{:<7} {}{place}: {}",
                finding.severity.upper(),
                finding.code,
                finding.message
            );
        }
        let _ = writeln!(
            out,
            "{} error(s), {} warning(s)",
            self.error_count(),
            self.warning_count()
        );
        out
    }
}

/// A failure Python reports as a traceback: a file that cannot be read as text, or path data it cannot parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckError(pub String);

impl fmt::Display for CheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CheckError {}

type Checked = Result<(), CheckError>;

fn read_text(path: &Path) -> Result<String, CheckError> {
    fs::read_to_string(path)
        .map_err(|error| CheckError(format!("cannot read {}: {error}", path.display())))
}

/// Python's `Path.suffix`: from the last dot of the name, none for a leading dot only.
fn suffix(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    match name.rfind('.') {
        Some(at) if at > 0 => name[at..].to_owned(),
        _ => String::new(),
    }
}

/// The serde name of a plain enum (`large-text`, `light`).
fn word<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(Value::String(text)) => text,
        _ => String::new(),
    }
}

fn inside(kit: &Path, rel: &str, brand: &Brand) -> Option<std::path::PathBuf> {
    locate(kit, rel, &brand.family_dirs)
}

/// Check a kit. A kit whose `brand.yaml` does not load gives one `config-invalid` error per problem.
///
/// # Errors
///
/// A failure Python reports as a traceback (see [`CheckError`]).
pub fn run_check(kit: &Path) -> Result<Report, CheckError> {
    let mut report = Report::default();
    let brand = match load_brand(kit) {
        Ok(brand) => brand,
        Err(error) => {
            for problem in &error.problems {
                report.error("config-invalid", problem.as_str(), "brand.yaml");
            }
            return Ok(report);
        }
    };
    for problem in crate::identity::problems(&brand) {
        report.warning(problem.code, problem.message, &problem.place);
    }
    for notice in &brand.notices {
        // `check_banner` looks at the font the banner really gets.
        if notice.code != crate::light::BANNER_GLYPHS {
            report.warning(notice.code, notice.message.as_str(), "brand.yaml");
        }
    }
    if !brand.profile_given {
        report.warning(
            "profile-missing",
            "no `profile:`, so the kit counts as `web`; name one: web, cli, library, docs or org",
            "brand.yaml",
        );
    }
    check_contrast(kit, &brand, &mut report);
    check_palette(&brand, &mut report);
    check_cvd(&brand, &mut report);
    check_fonts(kit, &brand, &mut report);
    for asset in &brand.assets {
        check_asset(kit, &brand, asset, &mut report)?;
    }
    check_generated(kit, &brand, &mut report);
    check_book(kit, &brand, &mut report)?;
    check_development(kit, &brand, &mut report)?;
    check_legal(kit, &brand, &mut report);
    Ok(report)
}

fn check_legal(kit: &Path, brand: &Brand, report: &mut Report) {
    let Some(legal) = &brand.legal else {
        report.warning(
            "licence-missing",
            "no `legal:` block: the artwork has no owner or licence (add `legal: {owner, artwork_license}`; \
             all rights reserved is `LicenseRef-All-Rights-Reserved`)",
            "brand.yaml",
        );
        return;
    };
    let mut seen: HashSet<(&str, Option<&str>)> = HashSet::new();
    let default = (
        "legal".to_owned(),
        legal.artwork_license.as_str(),
        legal.license_file.as_deref(),
    );
    let assets = brand
        .assets
        .iter()
        .map(|asset| match legal.assets.get(&asset.id) {
            Some(own) => (
                format!("legal.assets.{}", asset.id),
                own.artwork_license.as_str(),
                own.license_file.as_deref(),
            ),
            None => default.clone(),
        });
    // `generated/` is under the default licence, whatever the assets override.
    for (place, licence, text_file) in assets.chain([default.clone()]) {
        if !is_license_ref(licence) || !seen.insert((licence, text_file)) {
            continue;
        }
        let text_file = text_file.filter(|file| !file.is_empty());
        let target = text_file.and_then(|file| inside(kit, file, brand));
        if target.is_none_or(|path| !path.is_file()) {
            let note = text_file.map_or_else(String::new, |file| format!(" ({file} not found)"));
            report.error(
                "licence-text-missing",
                format!(
                    "licence {licence} needs its text in the kit: set `license_file` to a file in the kit{note}"
                ),
                &place,
            );
        }
    }
}

fn check_development(kit: &Path, brand: &Brand, report: &mut Report) -> Checked {
    let Some(development) = &brand.development else {
        return Ok(());
    };
    for item in &development.items {
        for variant in &item.variants {
            let Some(path) = &variant.path else {
                continue;
            };
            let place = format!("development.items.{}.variants.{}", item.id, variant.id);
            match inside(kit, path, brand) {
                None => report.error(
                    "dev-variant-path",
                    "variant path leaves the kit directory",
                    &place,
                ),
                Some(target) if !target.is_file() => report.error(
                    "dev-variant-missing",
                    format!("variant file {} does not exist", py_repr(path)),
                    &place,
                ),
                Some(target) if suffix(&target) == ".svg" => {
                    check_variant_svg(&read_text(&target)?, &place, report);
                }
                Some(target) => check_variant_raster(&target, path, &place, report),
            }
        }
    }
    Ok(())
}

/// A variant that is not an SVG must be a readable PNG or JPG, as its name says.
fn check_variant_raster(target: &Path, path: &str, place: &str, report: &mut Report) {
    let Some(mime) = devtab::raster_mime(path) else {
        report.error(
            "dev-variant-not-svg",
            format!(
                "variant file {} must be .svg, .png, .jpg or .jpeg",
                py_repr(path)
            ),
            place,
        );
        return;
    };
    if !fs::read(target).is_ok_and(|bytes| devtab::is_raster(mime, &bytes)) {
        report.error(
            "dev-variant-not-raster",
            format!("variant file {} is not an {mime} file", py_repr(path)),
            place,
        );
    }
}

fn check_variant_svg(text: &str, place: &str, report: &mut Report) {
    for issue in scan_safety(text) {
        report.error(issue.code, issue.message, place);
    }
    if let Err(error) = svgtools::parse(text) {
        report.error(
            "svg-invalid",
            format!("not well-formed XML: {error}"),
            place,
        );
        return;
    }
    if is_animated(text)
        && (!svgtools::has_reduced_motion_block(text) || animation::unguarded_animation(text))
    {
        report.error(
            "reduced-motion-missing",
            "the variant animates but is not guarded by `prefers-reduced-motion` (WCAG 2.3.3)",
            place,
        );
    }
}

fn check_book(kit: &Path, brand: &Brand, report: &mut Report) -> Checked {
    for download in &brand.book.downloads {
        match inside(kit, &download.path, brand) {
            None => report.error(
                "download-path",
                "download path leaves the kit directory",
                &download.path,
            ),
            // A missing generated/ file is the `not-built` warning's business.
            Some(target)
                if !target.is_file()
                    && !download.path.starts_with(&format!("{GENERATED_DIR}/")) =>
            {
                report.warning(
                    "download-missing",
                    "the download target does not exist (run `brandforge build`?)",
                    &download.path,
                );
            }
            Some(_) => {}
        }
    }
    for section in &brand.book.sections {
        for (code, rel) in &section.files {
            let place = format!("book.sections.{}.files.{code}", section.id);
            let Some(target) = inside(kit, rel, brand).filter(|target| target.is_file()) else {
                report.error(
                    "section-missing",
                    format!(
                        "section file {} is missing or outside the kit",
                        py_repr(rel)
                    ),
                    &place,
                );
                continue;
            };
            let ending = suffix(&target);
            if ![".md", ".html"].contains(&ending.to_lowercase().as_str()) {
                report.error(
                    "section-type",
                    format!("section file {} must be .md or .html", py_repr(rel)),
                    &place,
                );
                continue;
            }
            let text = read_text(&target)?;
            for reason in booktext::unsafe_reasons(&text, &ending) {
                report.error("section-unsafe", format!("{reason} in {rel}"), &place);
            }
        }
    }
    Ok(())
}

fn check_contrast(kit: &Path, brand: &Brand, report: &mut Report) {
    report.contrast = contrast_rows(brand);
    if report.contrast.is_empty() {
        report.warning(
            "contrast-none",
            "no text or UI colour pairs are declared under `pairs`",
            "brand.yaml",
        );
    }
    for row in &report.contrast.clone() {
        if !row.passes_declared {
            report.error(
                "contrast-fail",
                format!(
                    "{}: {} {} on {} {} is {:.2}:1, needs {}:1 ({}, {})",
                    word(&row.theme),
                    row.fg,
                    row.fg_hex,
                    row.bg,
                    row.bg_hex,
                    row.ratio,
                    py_float(row.required),
                    word(&row.kind),
                    word(&row.level).to_uppercase(),
                ),
                "brand.yaml",
            );
        }
    }
    let toolbar = toolbar_rows(kit, brand);
    for row in &toolbar {
        if !row.passes_declared {
            report.warning(
                "extension-contrast",
                format!(
                    "{} on the {} {}: its best colour {} is {:.2}:1, needs {}:1 (change icons.background_role or \
                     the mark colours)",
                    row.fg,
                    row.bg,
                    row.bg_hex,
                    row.fg_hex,
                    row.ratio,
                    py_float(row.required),
                ),
                "brand.yaml",
            );
        }
    }
    report.contrast.extend(toolbar);
    let terminal = terminal_rows(brand);
    for row in &terminal {
        if !row.passes_declared {
            let backgrounds = row
                .use_
                .strip_prefix("Terminal text (")
                .unwrap_or(&row.use_);
            let backgrounds = backgrounds.strip_suffix(')').unwrap_or(backgrounds);
            report.error(
                "terminal-contrast",
                format!(
                    "{}: text role {} {} is under {}:1 on both terminal backgrounds ({backgrounds})",
                    word(&row.theme),
                    row.fg,
                    row.fg_hex,
                    py_float(row.required),
                ),
                &format!("roles.{}", row.fg),
            );
        }
    }
    report.contrast.extend(terminal);
    check_mark_contrast(kit, brand, report);
    check_banner(kit, brand, report);
}

/// The mark and the favicon show on the kit's own paper. No `contrast` rows: those mirror the Python reference.
fn check_mark_contrast(kit: &Path, brand: &Brand, report: &mut Report) {
    let judged = mark_contrast::faint(kit, brand);
    if judged.no_paper {
        report.warning(
            "mark-contrast-none",
            "no `paper` role: the contrast of the mark and the favicon is not checked",
            "brand.yaml",
        );
    }
    for drawing in judged.found {
        let code = if drawing.severity == Severity::Note {
            "mark-contrast-none"
        } else {
            "mark-contrast"
        };
        report.add(code, drawing.severity, drawing.message, &drawing.path);
    }
}

/// The README banner text reads on GitHub's light and dark page; a banner without a font is the mark only.
fn check_banner(kit: &Path, brand: &Brand, report: &mut Report) {
    let faces = banner::banner_faces(kit, brand);
    if faces.is_empty() {
        if brand.assets.iter().any(|asset| asset.form == Form::Mark) {
            report.warning(
                "banner-no-font",
                "no font file in the kit: the README banner and social cards show the mark only \
                 (add `files` to a `fonts` family)",
                "brand.yaml",
            );
        }
        return;
    }
    let language = &brand.default_language;
    let named = format!(
        "{}{}",
        brand.name.get(language).map_or("", String::as_str),
        brand.tagline.get(language).map_or("", String::as_str)
    );
    let missing = faces.iter().fold(named, |rest, face| face.missing(&rest));
    if !missing.is_empty() {
        report.warning(
            "banner-glyph-missing",
            format!(
                "the banner font has no glyph for {} in the {language} name or tagline: it draws an empty box \
                 (use a font file that covers them)",
                py_repr(&missing),
            ),
            "brand.yaml",
        );
    }
    let rows = banner::contrast_rows(kit, brand);
    for row in &rows {
        if !row.passes_declared {
            report.warning(
                "banner-contrast",
                format!(
                    "{} {} on the {} page {} is {:.2}:1, needs {}:1 (change the `ink` role)",
                    row.fg,
                    row.fg_hex,
                    row.bg,
                    row.bg_hex,
                    row.ratio,
                    py_float(row.required),
                ),
                "brand.yaml",
            );
        }
    }
    report.contrast.extend(rows);
}

fn light_of<'a>(brand: &'a Brand, token: &'a str) -> &'a str {
    brand
        .roles
        .get(token)
        .map_or(token, |role| role.light.as_str())
}

fn check_palette(brand: &Brand, report: &mut Report) {
    let covered: BTreeSet<String> = brand
        .colour_map
        .keys()
        .map(|key| normalise_hex(light_of(brand, key)))
        .collect();
    let mut seen: Vec<(String, String, String)> = Vec::new();
    for (name, role) in &brand.roles {
        let light = normalise_hex(&role.light);
        let dark = normalise_hex(&role.dark);
        let first = seen.iter().find(|(shared, _, _)| *shared == light);
        if let Some((_, first_name, first_dark)) = first
            && *first_dark != dark
            && !covered.contains(&light)
        {
            report.warning(
                "colour-map-ambiguous",
                format!(
                    "roles {} and {} share the light value {light} but differ in dark ({first_dark} vs {dark}); \
                     masters get the first role's dark value. Pick one per asset in `assets[].colour_map` or \
                     `colour_map`, or give the asset a `dark_path` master",
                    py_repr(first_name),
                    py_repr(name),
                ),
                "brand.yaml",
            );
        }
        if first.is_none() {
            seen.push((light, name.clone(), dark));
        }
    }
}

fn check_cvd(brand: &Brand, report: &mut Report) {
    for row in cvd_rows(brand, false) {
        if !row.passes {
            report.warning(
                "cvd-indistinct",
                format!(
                    "{}, {}: {} {} and {} {} differ by only {:.1} (CIEDE2000), needs {}; do not rely on colour \
                     alone",
                    word(&row.theme),
                    row.simulation,
                    row.first,
                    row.first_hex,
                    row.second,
                    row.second_hex,
                    row.delta_e,
                    short_number(row.minimum),
                ),
                "brand.yaml",
            );
        }
    }
}

fn check_fonts(kit: &Path, brand: &Brand, report: &mut Report) {
    for (name, font) in &brand.fonts {
        if font
            .fallback
            .last()
            .is_some_and(|family| !is_generic(family))
        {
            report.warning(
                "font-fallback-generic",
                format!(
                    "font {}: the fallback stack should end with a generic family (sans-serif, serif, monospace)",
                    py_repr(name)
                ),
                "brand.yaml",
            );
        }
        if !font.files.is_empty() {
            check_font_files(kit, brand, name, font, report);
        }
    }
}

fn check_font_files(kit: &Path, brand: &Brand, name: &str, font: &Font, report: &mut Report) {
    let name_repr = py_repr(name);
    if is_ofl(font) {
        let licence = font
            .license_file
            .as_deref()
            .filter(|file| !file.is_empty())
            .and_then(|file| inside(kit, file, brand));
        if licence.is_none_or(|path| !path.is_file()) {
            let note = font
                .license_file
                .as_deref()
                .filter(|file| !file.is_empty())
                .map_or_else(String::new, |file| format!(" ({file} not found)"));
            report.error(
                "font-license-missing",
                format!(
                    "font {name_repr}: licence {} requires shipping its licence text; set `license_file` to a \
                     file in the kit{note}",
                    font.license.as_deref().unwrap_or_default(),
                ),
                "brand.yaml",
            );
        }
    }
    let required = required_for(brand, font);
    for file in &font.files {
        let Some(path) = inside(kit, &file.path, brand).filter(|path| path.is_file()) else {
            report.error(
                "font-file-missing",
                format!("font {name_repr}: file {} does not exist", file.path),
                &file.path,
            );
            continue;
        };
        let magic = fs::read(&path).is_ok_and(|bytes| bytes.starts_with(WOFF2_MAGIC));
        if suffix(&path).to_lowercase() != ".woff2" || !magic {
            report.error(
                "font-not-woff2",
                format!(
                    "font {name_repr}: {} is not a woff2 file (convert it; woff2 is the only format served)",
                    file.path
                ),
                &file.path,
            );
            continue;
        }
        match missing_chars(&path, required, file.unicode_range.as_deref()) {
            Err(error) => report.error(
                "font-unreadable",
                format!("font {name_repr}: {} cannot be read ({error})", file.path),
                &file.path,
            ),
            Ok(missing) if !missing.is_empty() => report.error(
                "font-glyphs-missing",
                format!(
                    "font {name_repr}: {} lacks {} required character(s): {}",
                    file.path,
                    missing.chars().count(),
                    listed(&missing),
                ),
                &file.path,
            ),
            Ok(_) => {}
        }
    }
}

fn listed(chars: &str) -> String {
    chars
        .chars()
        .map(|c| format!("{c} (U+{:04X})", u32::from(c)))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The file `build` writes for the asset: the master with its animation CSS (or the master itself).
fn animated_text(text: String, asset: &Asset, report: &mut Report) -> Result<String, CheckError> {
    let Some(spec) = &asset.animation else {
        return Ok(text);
    };
    for message in animation::problems(&text, spec) {
        report.error("animation-invalid", message, &asset.path);
    }
    animation::render(&text, spec).map_err(|error| CheckError(error.to_string()))
}

fn check_asset(kit: &Path, brand: &Brand, asset: &Asset, report: &mut Report) -> Checked {
    let place = asset.path.as_str();
    if let Some(text) = brand.made.get(&asset.path) {
        return check_master(kit, brand, asset, text, report);
    }
    let id = py_repr(&asset.id);
    let Some(target) = inside(kit, &asset.path, brand) else {
        report.error(
            "asset-path",
            format!("asset {id} path leaves the kit directory"),
            place,
        );
        return Ok(());
    };
    if !target.is_file() {
        report.error(
            "asset-missing",
            format!("asset {id} is listed but the file does not exist"),
            place,
        );
        return Ok(());
    }
    if suffix(&target) != ".svg" {
        report.error(
            "asset-not-svg",
            format!("asset {id}: masters must be .svg files"),
            place,
        );
        return Ok(());
    }
    let text = animated_text(read_text(&target)?, asset, report)?;
    check_master(kit, brand, asset, &text, report)
}

/// The rules for the text of a master, read from its file or generated by `mark:`.
fn check_master(
    kit: &Path,
    brand: &Brand,
    asset: &Asset,
    text: &str,
    report: &mut Report,
) -> Checked {
    let place = asset.path.as_str();
    let budget =
        asset
            .max_bytes
            .filter(|bytes| *bytes > 0)
            .unwrap_or(if assets::is_animated(asset) {
                brand.budgets.animated_svg_bytes
            } else {
                brand.budgets.svg_bytes
            });
    let size = text.len();
    if u64::try_from(size).is_ok_and(|size| size > budget) {
        report.error(
            "svg-size",
            format!("{size} bytes is over the budget of {budget} bytes"),
            place,
        );
    }
    for issue in scan_safety(text) {
        report.error(issue.code, issue.message, place);
    }
    let root = match svgtools::parse(text) {
        Ok(root) => root,
        Err(error) => {
            report.error(
                "svg-invalid",
                format!("not well-formed XML: {error}"),
                place,
            );
            return Ok(());
        }
    };
    match view_box(&root) {
        None => report.error("svg-no-viewbox", "the root <svg> needs a viewBox", place),
        Some(view) => {
            if is_square_form(asset.form)
                && (view[2] - view[3]).abs() > SQUARE_TOLERANCE * view[2].max(view[3])
            {
                report.warning(
                    "svg-not-square",
                    format!(
                        "form {} should have a square viewBox ({}x{})",
                        py_repr(&word(&asset.form)),
                        short_number(view[2]),
                        short_number(view[3]),
                    ),
                    place,
                );
            }
        }
    }
    check_colours(brand, asset, text, report, place);
    check_dark_master(kit, brand, asset, report)?;
    check_lockup(kit, brand, asset, report);
    check_dark_look(brand, asset, &root, report, place);
    check_motion(asset, text, report, place);
    check_safe_zone(asset, &root, report, place);
    Ok(())
}

fn check_colours(brand: &Brand, asset: &Asset, text: &str, report: &mut Report, place: &str) {
    for value in svgtools::unsupported_colours(text) {
        report.warning(
            "svg-colour-unsupported",
            format!(
                "colour {} cannot be remapped for dark or mono variants; use #RRGGBB",
                py_repr(&value)
            ),
            place,
        );
    }
    let mapping = dark_mapping(brand, Some(asset));
    // A dark block holds dark values, the rest of the master light ones.
    let mut light = String::new();
    let mut dark = String::new();
    for piece in svgtools::scheme_pieces(text) {
        match piece {
            Piece::Plain(plain) => light.push_str(plain),
            Piece::Block {
                dark: true, body, ..
            } => dark.push_str(body),
            Piece::Block { whole, .. } => light.push_str(whole),
        }
    }
    let unmapped: Vec<String> = svgtools::used_colours(&light)
        .into_iter()
        .filter(|colour| !mapping.contains_key(colour))
        .collect();
    let dark_values: BTreeSet<String> = brand
        .roles
        .values()
        .map(|role| svgtools::normalise_hex(&role.dark))
        .collect();
    let stray: Vec<String> = svgtools::used_colours(&dark)
        .into_iter()
        .filter(|colour| !dark_values.contains(colour))
        .collect();
    if !stray.is_empty() {
        report.warning(
            "svg-colour-not-a-role",
            format!(
                "colours {} in the dark-scheme block match no role's dark value",
                stray.join(", ")
            ),
            place,
        );
    }
    if !unmapped.is_empty() {
        report.warning(
            "svg-colour-not-a-role",
            format!(
                "colours {} match no role's light value and stay the same in the dark variant",
                unmapped.join(", ")
            ),
            place,
        );
    }
}

/// A background tile that turns from dark to light (or back) under the colour mapping changes the look.
///
/// A hand-made `dark_path` master is the author's choice; a maskable icon has no dark use.
fn check_dark_look(brand: &Brand, asset: &Asset, root: &Element, report: &mut Report, place: &str) {
    if !asset.dark
        || asset
            .dark_path
            .as_deref()
            .is_some_and(|path| !path.is_empty())
        || asset.accept_dark_look
        || matches!(asset.form, Form::Maskable | Form::Mono)
    {
        return;
    }
    let Some(light) = tile_fill(root) else {
        return;
    };
    let mapping = dark_mapping(brand, Some(asset));
    let dark = mapping.get(&light).unwrap_or(&light);
    let (Some(light_rgb), Some(dark_rgb)) = (Rgb::parse(&light), Rgb::parse(dark)) else {
        return;
    };
    let flipped = (light_rgb.luminance() < MID_LUMINANCE) != (dark_rgb.luminance() < MID_LUMINANCE);
    if flipped && ratio(light_rgb, dark_rgb) >= LOOK_RATIO {
        report.warning(
            "dark-look",
            format!(
                "asset {}: its background tile is {light} in light mode and {dark} in the dark variant, so the \
                 mark looks very different; keep the colour (`colour_map: {{'{light}': '{light}'}}` on the \
                 asset), give a `dark_path` master, or accept the change with `accept_dark_look: true`",
                py_repr(&asset.id),
            ),
            place,
        );
    }
}

fn check_dark_master(kit: &Path, brand: &Brand, asset: &Asset, report: &mut Report) -> Checked {
    let Some(place) = asset.dark_path.as_deref() else {
        return Ok(());
    };
    let target =
        inside(kit, place, brand).filter(|target| suffix(target) == ".svg" && target.is_file());
    let Some(target) = target else {
        report.error(
            "dark-master",
            format!(
                "asset {}: dark_path must be an existing .svg in the kit",
                py_repr(&asset.id)
            ),
            place,
        );
        return Ok(());
    };
    let text = read_text(&target)?;
    for issue in scan_safety(&text) {
        report.error(issue.code, issue.message, place);
    }
    if let Err(error) = svgtools::parse(&text) {
        report.error(
            "svg-invalid",
            format!("not well-formed XML: {error}"),
            place,
        );
    }
    Ok(())
}

/// A lockup whose text cannot be drawn as paths keeps `<text>`, so it looks different without the font.
fn check_lockup(kit: &Path, brand: &Brand, asset: &Asset, report: &mut Report) {
    for (place, result) in lockup::of_asset(kit, brand, asset) {
        let kept = format!(
            "asset {} keeps <text>, which depends on the viewer's fonts",
            py_repr(&asset.id)
        );
        if result.no_font {
            report.warning(
                "lockup-no-font",
                format!("no font file in the kit: {kept} (add `files` to a `fonts` family)"),
                &place,
            );
        }
        if !result.missing.is_empty() {
            report.warning(
                "lockup-glyph-missing",
                format!(
                    "the font has no glyph for {}: {kept} (use a font file that covers them)",
                    py_repr(&result.missing)
                ),
                &place,
            );
        }
        if !result.unsupported.is_empty() {
            report.warning(
                "lockup-text-unsupported",
                format!("{}: {kept}", result.unsupported),
                &place,
            );
        }
    }
}

fn check_motion(asset: &Asset, text: &str, report: &mut Report, place: &str) {
    let animated = is_animated(text);
    if animated && !svgtools::has_reduced_motion_block(text) {
        report.error(
            "reduced-motion-missing",
            "the SVG animates but has no `prefers-reduced-motion` block (WCAG 2.3.3, technique C39)",
            place,
        );
    }
    if animated && animation::unguarded_animation(text) {
        report.error(
            "reduced-motion-unguarded",
            "CSS animation runs outside `@media (prefers-reduced-motion: no-preference)`, so the reduced-motion \
             user does not get the still frame",
            place,
        );
    }
    let declared = assets::is_animated(asset);
    if declared && !animated {
        report.warning(
            "animated-not-animated",
            "declared animated but nothing in the SVG animates",
            place,
        );
    }
    if animated && !declared {
        report.warning(
            "animated-undeclared",
            "the SVG animates; declare it `animated: true`",
            place,
        );
    }
}

fn check_safe_zone(asset: &Asset, root: &Element, report: &mut Report, place: &str) {
    let Some(radius) = asset
        .safe_radius
        .filter(|radius| *radius != 0.0)
        .or_else(|| safe_radius_of(asset.form))
    else {
        return;
    };
    let view = view_box(root);
    let extent = measure_extent(root);
    let (Some(view), Some(extent)) = (view, extent) else {
        return;
    };
    let limit = radius * view[2].min(view[3]);
    if extent.reach > limit + SAFE_TOLERANCE * view[2] {
        report.error(
            "safe-zone-outside",
            format!(
                "content reaches {:.2} from the centre; the {} safe zone is a circle of radius {limit:.2} \
                 ({:.0}% of the width)",
                extent.reach,
                word(&asset.form),
                radius * 100.0,
            ),
            place,
        );
    }
    if !extent.unverified.is_empty() {
        let reasons: BTreeSet<&str> = extent.unverified.iter().map(String::as_str).collect();
        report.warning(
            "safe-zone-unverified",
            format!(
                "safe zone not fully verified ({}); only plain shapes without transforms are measured, so check \
                 these by eye in the preview",
                reasons.into_iter().collect::<Vec<_>>().join("; ")
            ),
            place,
        );
    }
}

fn check_generated(kit: &Path, brand: &Brand, report: &mut Report) {
    if !kit.join(build::MANIFEST_FILE).is_file() {
        report.warning(
            "not-built",
            "nothing is built yet; run `brandforge build`",
            GENERATED_DIR,
        );
        return;
    }
    let outlined = outlined_ids(kit, brand);
    for record in records_with(brand, |asset| outlined.contains(&asset.id)) {
        if record.generated && !kit.join(&record.path).is_file() {
            report.error(
                "asset-missing",
                format!(
                    "generated asset {} is missing; run `brandforge build`",
                    py_repr(&record.id)
                ),
                &record.path,
            );
        }
    }
    // Text outputs (tokens, variants, favicon) are cheap to recompute; PNG and ICO need rendering and are not compared.
    match build::build(kit, brand, true, false) {
        Err(error) => report.warning(
            "generated-unchecked",
            format!("cannot compare the generated files: {error}"),
            GENERATED_DIR,
        ),
        Ok(built) => {
            for rel in built.stale {
                report.warning(
                    "generated-stale",
                    "differs from what `brandforge build` would write",
                    &rel,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An SVG that declares an entity is a finding, not a failure of the run.
    #[test]
    fn entity_declaration_is_a_finding() {
        let text = "<!DOCTYPE svg [<!ENTITY a \"b\">]><svg viewBox=\"0 0 1 1\">&a;</svg>";
        let mut report = Report {
            findings: Vec::new(),
            contrast: Vec::new(),
        };
        check_variant_svg(text, "mark.svg", &mut report);
        assert!(
            report.findings.iter().any(|f| f.code == "svg-invalid"),
            "{:?}",
            report.findings
        );
    }
}
