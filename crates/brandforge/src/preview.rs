//! The brand book page: `brandforge book` as one self-contained HTML page (no network) or as an embeddable fragment.
//!
//! Port of `src/brandforge/preview.py`; `tests/parity_book_page.rs` compares the text helpers with what the Python
//! reference computes, and `tests/book.rs` compares whole pages with the golden kit and the Python output digests.
//! The three templates (`preview.css`, `preview.js`, `anim.js`) are the Python package's own files, embedded with
//! `include_str!`. Python's `mimetypes` also reads the system `mime.types`; `mime_of` knows the common kit file
//! types only (an unknown one is `application/octet-stream`, as in Python).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt::{self, Write as _};
use std::fs;
use std::io;
use std::path::Path;
use std::sync::LazyLock;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use indexmap::IndexMap;
use regex::{Captures, Regex};
use serde::Serialize;

use crate::assets::{
    RecordTheme, Request, built_path, favicon_source, is_animated, parse_form, records_with,
    resolve,
};
use crate::banner::html_escape;
use crate::booktext;
use crate::build::{BuildError, asset_text, dark_version, outlined_ids, plan, read_master};
use crate::colour::{ContrastRow, CvdRow, contrast_rows, cvd_rows};
use crate::devtab;
use crate::fonts::{self, embedded_size, font_faces, locate, size_text};
use crate::lockup;
use crate::model::{Asset, Audience, Brand, CoreValue, Form, Localized, Theme};
use crate::preview_text::{english, sample, ui};
use crate::scope::{scope_css, strip_comments};
use crate::svgtools;
use crate::text::{json_string, py_float, py_repr, short_number};
use crate::tokens::font_stack;

const PREVIEW_CSS: &str = include_str!("../assets/templates/preview.css");
const PREVIEW_JS: &str = include_str!("../assets/templates/preview.js");
const ANIM_JS: &str = include_str!("../assets/templates/anim.js");

/// The forms the resolver table lists, in order.
const RESOLVE_FORMS: [&str; 8] = [
    "mark",
    "small-mark",
    "circle-safe",
    "still",
    "animated",
    "maskable",
    "mono",
    "favicon",
];
/// A download larger than this is not inlined into a fragment.
const MAX_INLINE_DOWNLOAD: usize = 512 * 1024;

/// Why a page could not be made: a bad option (exit 2), or a kit that cannot be rendered (exit 1).
#[derive(Debug)]
pub enum RenderError {
    Usage(String),
    Build(BuildError),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(text) => f.write_str(text),
            Self::Build(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for RenderError {}

impl From<BuildError> for RenderError {
    fn from(error: BuildError) -> Self {
        Self::Build(error)
    }
}

fn svg_error(error: &impl fmt::Display) -> BuildError {
    BuildError(error.to_string())
}

pub const SIZES: [u32; 3] = [16, 32, 64];
pub const CROPS: [&str; 3] = ["square", "circle", "rounded"];
pub const FRAGMENT_ROOT: &str = ".bk-book";

const FALLBACK_COLOURS: [(&str, &str, &str); 7] = [
    ("paper", "#FFFFFF", "#101418"),
    ("surface", "#F3F5F7", "#1A2026"),
    ("ink", "#14181C", "#E8ECF0"),
    ("muted", "#4A5560", "#A8B3BE"),
    ("primary", "#0B5FFF", "#8AB4FF"),
    ("on-primary", "#FFFFFF", "#101418"),
    ("focus", "#0B5FFF", "#8AB4FF"),
];

const SVG_ATTRS: &str = r#"viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false""#;

fn body(name: &str) -> &'static str {
    match name {
        "light" => {
            r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>"#
        }
        "dark" => r#"<path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z"/>"#,
        "system" => {
            r#"<circle cx="12" cy="12" r="9"/><path d="M12 3a9 9 0 0 1 0 18z" fill="currentColor"/>"#
        }
        "globe" => {
            r#"<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/>"#
        }
        "check" => r#"<path d="M5 12.5l4.5 4.5L19 7.5"/>"#,
        "print" => {
            r#"<path d="M6 9V3h12v6M6 18H4v-7h16v7h-2"/><rect x="6" y="14" width="12" height="7"/>"#
        }
        _ => "",
    }
}

fn icon(css_class: &str, name: &str) -> String {
    format!(
        r#"<svg class="{css_class}" {SVG_ATTRS}>{}</svg>"#,
        body(name)
    )
}

/// `ICONS[name]`: the icon with the class `ic` (`ic ck` for the check mark).
#[must_use]
pub fn icons(name: &str) -> String {
    icon(if name == "check" { "ic ck" } else { "ic" }, name)
}

/// `MODE_ICONS[mode]`: one of the three theme icons, tagged with its mode.
#[must_use]
pub fn mode_icon(mode: &str) -> String {
    icon(&format!("ic i-{mode}"), mode)
}

/// `_spans`: one `<span data-lang>` per language; CSS shows only the active one.
fn spans(codes: &[&str], text_of: impl Fn(&str) -> String) -> String {
    codes
        .iter()
        .map(|code| {
            format!(
                r#"<span data-lang="{code}" lang="{code}">{}</span>"#,
                html_escape(&text_of(code))
            )
        })
        .collect::<Vec<String>>()
        .concat()
}

/// `_blocks`: one `<div data-lang>` per language around its HTML.
fn blocks(codes: &[&str], html_of: impl Fn(&str) -> String) -> String {
    codes
        .iter()
        .map(|code| {
            format!(
                r#"<div data-lang="{code}" lang="{code}">{}</div>"#,
                html_of(code)
            )
        })
        .collect::<Vec<String>>()
        .concat()
}

fn of<'a>(texts: &'a Localized, code: &str) -> &'a str {
    texts.get(code).map_or("", String::as_str)
}

/// The page state the text helpers share (`_Page`).
pub struct Page<'a> {
    pub brand: &'a Brand,
    pub codes: Vec<&'a str>,
    /// Prefix of every section id, so a fragment can sit next to other content.
    pub idp: String,
    /// False: no replay or loop buttons (nothing would run them).
    pub scripted: bool,
    /// False: no `@font-face` rules; the host inlines the font files.
    pub embed_fonts: bool,
    /// False: no "Files" section (the list of kit files), for a host that must not carry one.
    pub files_section: bool,
}

impl<'a> Page<'a> {
    #[must_use]
    pub fn new(brand: &'a Brand, idp: &str) -> Self {
        Self {
            brand,
            codes: brand.languages.iter().map(|l| l.code.as_str()).collect(),
            idp: idp.to_owned(),
            scripted: true,
            embed_fonts: true,
            files_section: true,
        }
    }

    /// An interface string in every language.
    #[must_use]
    pub fn ui(&self, key: &str) -> String {
        spans(&self.codes, |code| {
            ui(code, key).unwrap_or_default().to_owned()
        })
    }

    /// A brand text in every language.
    #[must_use]
    pub fn loc(&self, texts: &Localized) -> String {
        spans(&self.codes, |code| of(texts, code).to_owned())
    }

    #[must_use]
    pub fn sid(&self, name: &str) -> String {
        format!(r#"id="{}{name}""#, self.idp)
    }

    fn scroll_label() -> String {
        html_escape(english("scroll_label").unwrap_or_default())
    }

    fn scroll(table: &str) -> String {
        format!(
            r#"<div class="scroll" tabindex="0" role="region" aria-label="{}">{table}</div>"#,
            Self::scroll_label()
        )
    }
}

fn role(brand: &Brand, name: &str) -> (String, String) {
    if let Some(found) = brand.roles.get(name) {
        return (found.light.to_uppercase(), found.dark.to_uppercase());
    }
    FALLBACK_COLOURS
        .iter()
        .find(|(known, _, _)| *known == name)
        .map(|(_, light, dark)| ((*light).to_owned(), (*dark).to_owned()))
        .unwrap_or_default()
}

fn role_names(brand: &Brand) -> Vec<&str> {
    let mut names: Vec<&str> = FALLBACK_COLOURS.iter().map(|(name, _, _)| *name).collect();
    for name in brand.roles.keys() {
        if !names.contains(&name.as_str()) {
            names.push(name);
        }
    }
    names
}

fn vars(brand: &Brand) -> (String, String) {
    let mut light = String::new();
    let mut dark = String::new();
    for name in role_names(brand) {
        let (l, d) = role(brand, name);
        let _ = write!(light, "--bk-{name}:{l};");
        let _ = write!(dark, "--bk-{name}:{d};");
    }
    let (paper_light, paper_dark) = role(brand, "paper");
    let _ = write!(light, "--bk-bg:{paper_light};");
    let _ = write!(dark, "--bk-bg:{paper_dark};");
    (light, dark)
}

fn extras(brand: &Brand) -> String {
    let mut out = String::new();
    if let Some(sans) = brand.fonts.get("sans") {
        let _ = write!(out, "--bk-font:{};", font_stack(sans));
    }
    if let Some(mono) = brand.fonts.get("mono") {
        let _ = write!(out, "--bk-mono:{};", font_stack(mono));
    }
    out.push_str(
        "--bk-line:color-mix(in srgb,var(--bk-ink) 14%,transparent);\
         --bk-line-strong:color-mix(in srgb,var(--bk-ink) 45%,transparent);",
    );
    let (light, dark) = role(brand, "paper");
    let _ = write!(out, "--tile-light:{light};--tile-dark:{dark};");
    out
}

/// Page variables (`--bk-*`) from the brand roles, switched like tokens.css; print always uses light.
#[must_use]
pub fn theme_css(brand: &Brand) -> String {
    let (light, dark) = vars(brand);
    let extra = extras(brand);
    let paper = role(brand, "paper").0;
    format!(
        ":root{{color-scheme:light;{light}{extra}}}\
         @media (prefers-color-scheme:dark){{:root:not([data-theme=\"light\"]){{color-scheme:dark;{dark}}}}}\
         :root[data-theme=\"dark\"]{{color-scheme:dark;{dark}}}\
         :root[data-theme=\"light\"]{{color-scheme:light;{light}}}\
         @media print{{:root:root:root:root{{color-scheme:light;{light}--tile-dark:{paper};}}}}"
    )
}

/// `_theme_css` for a fragment: every rule is scoped to [`FRAGMENT_ROOT`] and the host's theme attribute.
#[must_use]
pub fn theme_css_scoped(brand: &Brand, theme_attr: &str) -> String {
    let (light, dark) = vars(brand);
    let extra = extras(brand);
    let paper = role(brand, "paper").0;
    let root = FRAGMENT_ROOT;
    format!(
        "{root}{{color-scheme:light;{light}{extra}}}\
         @media (prefers-color-scheme:dark){{:root:not([{theme_attr}=\"light\"]) {root}{{color-scheme:dark;{dark}}}}}\
         :root[{theme_attr}=\"dark\"] {root}{{color-scheme:dark;{dark}}}\
         :root[{theme_attr}=\"light\"] {root}{{color-scheme:light;{light}}}\
         @media print{{{root}{root}{root}{root}{{color-scheme:light;{light}--tile-dark:{paper};}}}}"
    )
}

#[must_use]
pub fn visibility_css(codes: &[&str]) -> String {
    codes
        .iter()
        .map(|c| format!(r#":root[lang="{c}"] [data-lang]:not([data-lang="{c}"]){{display:none}}"#))
        .collect::<Vec<String>>()
        .concat()
}

#[must_use]
pub fn visibility_css_scoped(brand: &Brand, lang_attr: &str) -> String {
    let root = FRAGMENT_ROOT;
    let mut out = format!(
        r#"{root} [data-lang]:not([data-lang="{}"]){{display:none}}"#,
        brand.default_language
    );
    for lang in &brand.languages {
        let code = &lang.code;
        let _ = write!(
            out,
            r#"[{lang_attr}="{code}"] {root} [data-lang]{{display:none}}[{lang_attr}="{code}"] {root} [data-lang="{code}"]{{display:revert}}"#
        );
    }
    out
}

#[must_use]
pub fn data_uri(svg: &str) -> String {
    format!("data:image/svg+xml;base64,{}", STANDARD.encode(svg))
}

#[must_use]
pub fn adapt(svg: &str, ink: &str) -> String {
    svg.replace("currentColor", ink)
}

fn menu_button(page: &Page, group: &str, icon: &str, extra: &str) -> String {
    format!(
        r#"<button type="button" class="mbtn" aria-haspopup="menu" aria-expanded="false">{icon}{extra}<span class="sr">{}</span></button>"#,
        page.ui(group)
    )
}

fn menu(group: &str, button: &str, items: &str) -> String {
    format!(
        r#"<div class="menu" data-menu="{group}">{button}<div class="mlist" role="menu" hidden>{items}</div></div>"#
    )
}

const MODES: [&str; 3] = ["light", "dark", "system"];

#[must_use]
pub fn theme_menu(page: &Page) -> String {
    let icons_html: String = MODES.iter().map(|m| mode_icon(m)).collect();
    let state: String = MODES
        .iter()
        .map(|m| format!(r#"<span class="cm cm-{m}">: {}</span>"#, page.ui(m)))
        .collect::<Vec<String>>()
        .concat();
    let button = format!(
        r#"<button type="button" class="mbtn" aria-haspopup="menu" aria-expanded="false">{icons_html}<span class="sr">{}{state}</span></button>"#,
        page.ui("theme")
    );
    let items: String = MODES
        .iter()
        .map(|m| {
            format!(
                r#"<button type="button" role="menuitemradio" class="mitem" aria-checked="false" tabindex="-1" data-value="{m}">{}<span>{}</span>{}</button>"#,
                icons(m),
                page.ui(m),
                icons("check")
            )
        })
        .collect::<Vec<String>>().concat();
    menu("theme", &button, &items)
}

#[must_use]
pub fn language_menu(page: &Page) -> String {
    let brand = page.brand;
    if brand.languages.len() < 2 {
        return String::new();
    }
    let shown = spans(&page.codes, |code| {
        brand
            .languages
            .iter()
            .find(|l| l.code == code)
            .map(|l| l.label.clone())
            .unwrap_or_default()
    });
    let button = menu_button(
        page,
        "language",
        &icons("globe"),
        &format!("<span>{shown}</span>"),
    );
    let items: String = brand
        .languages
        .iter()
        .map(|lang| {
            let code = html_escape(&lang.code);
            let name = lang
                .name
                .as_deref()
                .filter(|n| !n.is_empty())
                .unwrap_or(&lang.label);
            format!(
                r#"<button type="button" role="menuitemradio" class="mitem" aria-checked="false" tabindex="-1" data-value="{code}" lang="{code}">{}<span>{}</span>{}</button>"#,
                icons("globe"),
                html_escape(name),
                icons("check")
            )
        })
        .collect::<Vec<String>>().concat();
    menu("language", &button, &items)
}

#[must_use]
pub fn print_button(page: &Page) -> String {
    format!(
        r#"<button type="button" class="btn" id="print">{}<span>{}</span></button><p id="print-note" role="status" hidden>{}</p>"#,
        icons("print"),
        page.ui("print"),
        page.ui("print_note")
    )
}

/// Two CSS classes for one asset (on light, on dark); returns their class names.
pub fn tiles(
    css: &mut Vec<String>,
    light_svg: &str,
    dark_svg: &str,
    ink: (&str, &str),
) -> (String, String) {
    let names = (format!("i{}l", css.len()), format!("i{}d", css.len() + 1));
    css.push(format!(
        r#".{}{{background-image:url("{}")}}"#,
        names.0,
        data_uri(&adapt(light_svg, ink.0))
    ));
    css.push(format!(
        r#".{}{{background-image:url("{}")}}"#,
        names.1,
        data_uri(&adapt(dark_svg, ink.1))
    ));
    names
}

#[must_use]
pub fn tile_row(page: &Page, theme: &str, cls: &str) -> String {
    let groups: String = CROPS
        .iter()
        .map(|crop| {
            let px: String = SIZES
                .iter()
                .map(|size| {
                    format!(r#"<span class="px s{size} c-{crop} {cls}" aria-hidden="true"></span>"#)
                })
                .collect::<Vec<String>>()
                .concat();
            format!(r#"<div class="group">{px}</div>"#)
        })
        .collect::<Vec<String>>()
        .concat();
    let label = page.ui(if theme == "light" {
        "on_light"
    } else {
        "on_dark"
    });
    format!(r#"<div class="row-title">{label}</div><div class="tile tile-{theme}">{groups}</div>"#)
}

#[must_use]
pub fn card(title_html: &str, meta: &str, rows: &str, note: &str) -> String {
    format!(
        r#"<article class="card"><h3>{title_html}</h3><p class="meta">{meta}</p>{rows}{note}</article>"#
    )
}

/// The asset label with the variant named in each language (a UI string, so it is translated).
#[must_use]
pub fn label_of(page: &Page, asset: &Asset, form: Form) -> Localized {
    let base = asset.label.as_ref().unwrap_or(&page.brand.name);
    let key = match form {
        Form::Mono => Some("variant_mono"),
        Form::Favicon => Some("variant_favicon"),
        _ => None,
    };
    let Some(key) = key else {
        return base.clone();
    };
    page.codes
        .iter()
        .map(|code| {
            (
                (*code).to_owned(),
                format!("{} ({})", of(base, code), ui(code, key).unwrap_or_default()),
            )
        })
        .collect()
}

fn name_of<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn badge(page: &Page, passes: bool) -> String {
    format!(
        r#"<span class="badge" data-mark="{}">{}</span>"#,
        if passes { "✓" } else { "✗" },
        page.ui(if passes { "pass" } else { "fail" })
    )
}

fn contrast_row(page: &Page, row: &ContrastRow) -> String {
    format!(
        r#"<tr><td>{}</td><td><code>{}</code> / <code>{}</code></td><td>{}</td><td class="num">{:.2}:1</td><td class="num">{}:1 {}</td><td>{}</td><td>{}</td></tr>"#,
        page.ui(&name_of(&row.theme)),
        html_escape(&row.fg),
        html_escape(&row.bg),
        html_escape(&name_of(&row.kind)),
        row.ratio,
        py_float(row.required),
        name_of(&row.level).to_uppercase(),
        badge(page, row.passes_declared),
        html_escape(&row.use_)
    )
}

fn cvd_row(page: &Page, row: &CvdRow, swatches: &str) -> String {
    format!(
        r#"<tr><td>{}</td><td>{}</td><td>{swatches}</td><td class="num">{:.1}</td><td class="num">{}</td><td>{}</td></tr>"#,
        page.ui(&name_of(&row.theme)),
        page.ui(&format!("sim_{}", row.simulation)),
        row.delta_e,
        short_number(row.minimum),
        badge(page, row.passes)
    )
}

fn heads(page: &Page, keys: &[&str]) -> String {
    keys.iter()
        .map(|k| format!("<th>{}</th>", page.ui(k)))
        .collect::<Vec<String>>()
        .concat()
}

/// Status swatches as seen normally and under each simulation, labelled with text, for both themes.
fn cvd_section(page: &Page, css: &mut Vec<String>) -> String {
    let rows = cvd_rows(page.brand, true);
    if rows.is_empty() {
        return String::new();
    }
    let mut seen: HashSet<String> = css
        .iter()
        .map(|c| c.split('{').next().unwrap_or_default().to_owned())
        .collect();
    let mut body = String::new();
    for row in &rows {
        let mut swatches = String::new();
        for (name, hex) in [(&row.first, &row.first_hex), (&row.second, &row.second_hex)] {
            let cls = format!("cv-{}", hex.trim_start_matches('#'));
            if seen.insert(format!(".{cls}")) {
                css.push(format!(".{cls}{{background:{hex}}}"));
            }
            let _ = write!(
                swatches,
                r#"<span class="sw {cls}"></span><code>{}</code> {hex} "#,
                html_escape(name)
            );
        }
        body.push_str(&cvd_row(page, row, &swatches));
    }
    let head = heads(
        page,
        &["theme_col", "sim", "pair", "delta_e", "minimum", "declared"],
    );
    let table = Page::scroll(&format!(
        "<table><thead><tr>{head}</tr></thead><tbody>{body}</tbody></table>"
    ));
    format!(
        r#"<section {}><h2>{}</h2><p class="legend">{}</p>{table}</section>"#,
        page.sid("cvd"),
        page.ui("sec_cvd"),
        page.ui("cvd_legend")
    )
}

/// Role, contrast and colour-vision sections; appends the swatch classes to `css`.
#[must_use]
pub fn colour_tables(page: &Page, css: &mut Vec<String>) -> String {
    let brand = page.brand;
    let mut rows = String::new();
    for (name, found) in &brand.roles {
        let (light, dark) = (found.light.to_uppercase(), found.dark.to_uppercase());
        css.push(format!(
            ".sw-l-{name}{{background:{light}}}.sw-d-{name}{{background:{dark}}}"
        ));
        let meaning = found
            .meaning
            .as_ref()
            .filter(|m| !m.is_empty())
            .map(|m| page.loc(m))
            .unwrap_or_default();
        let _ = write!(
            rows,
            r#"<tr><th scope="row"><code>{}</code></th><td class="num"><span class="sw sw-l-{name}"></span>{light}</td><td class="num"><span class="sw sw-d-{name}"></span>{dark}</td><td>{meaning}</td></tr>"#,
            html_escape(name)
        );
    }
    let roles = Page::scroll(&format!(
        "<table><thead><tr>{}</tr></thead><tbody>{rows}</tbody></table>",
        heads(page, &["role", "light_value", "dark_value", "meaning"])
    ));
    let contrast: String = contrast_rows(brand)
        .iter()
        .map(|r| contrast_row(page, r))
        .collect();
    let head = heads(
        page,
        &[
            "theme_col",
            "pair",
            "kind",
            "ratio",
            "needs",
            "declared",
            "use",
        ],
    );
    let table = Page::scroll(&format!(
        "<table><thead><tr>{head}</tr></thead><tbody>{contrast}</tbody></table>"
    ));
    format!(
        r"<section {}><h2>{}</h2>{roles}</section><section {}><h2>{}</h2>{table}</section>{}",
        page.sid("colours"),
        page.ui("sec_colours"),
        page.sid("contrast"),
        page.ui("sec_contrast"),
        cvd_section(page, css)
    )
}

fn prose(codes: &[&str], text_of: impl Fn(&str) -> String) -> String {
    blocks(codes, |c| {
        format!(r#"<div class="prose">{}</div>"#, text_of(c))
    })
}

#[must_use]
pub fn story(page: &Page) -> String {
    let Some(text) = &page.brand.book.story else {
        return String::new();
    };
    let body = prose(&page.codes, |c| booktext::paragraphs(of(text, c)));
    format!(
        r"<section {}><h2>{}</h2>{body}</section>",
        page.sid("story"),
        page.ui("sec_story")
    )
}

#[must_use]
pub fn candidates(page: &Page) -> String {
    let items = &page.brand.book.candidates;
    if items.is_empty() {
        return String::new();
    }
    let mut rows = String::new();
    for item in items {
        let chosen = if item.chosen {
            format!(
                r#" <span class="badge" data-mark="✓">{}</span>"#,
                page.ui("chosen")
            )
        } else {
            String::new()
        };
        let note = item
            .note
            .as_ref()
            .filter(|n| !n.is_empty())
            .map(|n| page.loc(n))
            .unwrap_or_default();
        let _ = write!(
            rows,
            r#"<tr><td class="chosen">{}{chosen}</td><td>{note}</td></tr>"#,
            html_escape(&item.name)
        );
    }
    let table = Page::scroll(&format!(
        r#"<table class="cand"><thead><tr><th>{}</th><th>{}</th></tr></thead><tbody>{rows}</tbody></table>"#,
        page.ui("candidate"),
        page.ui("note")
    ));
    format!(
        r"<section {}><h2>{}</h2>{table}</section>",
        page.sid("candidates"),
        page.ui("sec_candidates")
    )
}

/// The legal section: the owner, the artwork licence and the localized trademark notice.
#[must_use]
pub fn legal(page: &Page) -> String {
    let Some(found) = &page.brand.legal else {
        return String::new();
    };
    let notice = found
        .trademark
        .as_ref()
        .map(|t| prose(&page.codes, |c| booktext::paragraphs(of(t, c))))
        .unwrap_or_default();
    let facts = format!(
        r#"<dl class="texts"><dt>{}</dt><dd>{}</dd><dt>{}</dt><dd><code>{}</code></dd></dl>"#,
        page.ui("legal_owner"),
        html_escape(&found.owner),
        page.ui("legal_licence"),
        html_escape(&found.artwork_license)
    );
    format!(
        r"<section {}><h2>{}</h2>{facts}{notice}</section>",
        page.sid("legal"),
        page.ui("sec_legal")
    )
}

/// The voice section: personality pairs, do/don't examples, banned words (per language) and spellings.
#[must_use]
pub fn voice(page: &Page) -> String {
    let Some(found) = &page.brand.voice else {
        return String::new();
    };
    let mut parts: Vec<String> = Vec::new();
    if !found.personality.is_empty() {
        let rows: String = found
            .personality
            .iter()
            .map(|t| {
                format!(
                    "<dt>{}</dt><dd>{} {}</dd>",
                    page.loc(&t.is_),
                    page.ui("voice_not"),
                    page.loc(&t.not_)
                )
            })
            .collect::<Vec<String>>()
            .concat();
        parts.push(format!(
            r#"<h3>{}</h3><dl class="texts">{rows}</dl>"#,
            page.ui("voice_personality")
        ));
    }
    if !found.do_dont.is_empty() {
        let rows: String = found
            .do_dont
            .iter()
            .map(|p| {
                format!(
                    "<tr><td>{}</td><td>{}</td></tr>",
                    page.loc(&p.r#do),
                    page.loc(&p.dont)
                )
            })
            .collect::<Vec<String>>()
            .concat();
        let table = Page::scroll(&format!(
            "<table><thead><tr><th>{}</th><th>{}</th></tr></thead><tbody>{rows}</tbody></table>",
            page.ui("do"),
            page.ui("dont")
        ));
        parts.push(format!("<h3>{}</h3>{table}", page.ui("voice_do_dont")));
    }
    if found.banned.values().any(|words| !words.is_empty()) {
        let by_code = blocks(&page.codes, |code| {
            let rows: String = found
                .banned
                .get(code)
                .map(Vec::as_slice)
                .unwrap_or_default()
                .iter()
                .map(|b| {
                    let replacement = match b.r#use.as_deref().filter(|u| !u.is_empty()) {
                        Some(u) => format!(
                            "{}: <strong>{}</strong>",
                            page.ui("voice_use"),
                            html_escape(u)
                        ),
                        None => "-".to_owned(),
                    };
                    format!(
                        "<dt><code>{}</code></dt><dd>{replacement}</dd>",
                        html_escape(&b.word)
                    )
                })
                .collect::<Vec<String>>()
                .concat();
            if rows.is_empty() {
                String::new()
            } else {
                format!(r#"<dl class="texts">{rows}</dl>"#)
            }
        });
        parts.push(format!("<h3>{}</h3>{by_code}", page.ui("voice_banned")));
    }
    if !found.spellings.is_empty() {
        let names = found
            .spellings
            .iter()
            .map(|s| format!("<code>{}</code>", html_escape(s)))
            .collect::<Vec<_>>()
            .join(" ");
        parts.push(format!(
            "<h3>{}</h3><p>{names}</p>",
            page.ui("voice_spellings")
        ));
    }
    if parts.is_empty() {
        return String::new();
    }
    format!(
        r"<section {}><h2>{}</h2>{}</section>",
        page.sid("brand-voice"),
        page.ui("sec_voice"),
        parts.concat()
    )
}

/// The brand-book sections the kit declares, each rendered from its per-language file.
///
/// # Errors
/// A section file that cannot be read.
pub fn custom_sections(page: &Page, kit: &Path) -> io::Result<String> {
    let mut out = String::new();
    for section in &page.brand.book.sections {
        let mut html = std::collections::HashMap::new();
        for code in &page.codes {
            let rel = section
                .files
                .get(*code)
                .filter(|f| !f.is_empty())
                .or_else(|| section.files.get(&page.brand.default_language))
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "section file"))?;
            let path = locate(kit, rel, &page.brand.family_dirs).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    format!("section file {rel:?} leaves the kit"),
                )
            })?;
            let suffix = path
                .extension()
                .map(|e| format!(".{}", e.to_string_lossy()))
                .unwrap_or_default();
            let text = fs::read_to_string(&path)?;
            html.insert(
                *code,
                format!(
                    r#"<div class="prose">{}</div>"#,
                    booktext::render(&text, &suffix)
                ),
            );
        }
        let _ = write!(
            out,
            r"<section {}><h2>{}</h2>{}</section>",
            page.sid(&section.id),
            page.loc(&section.title),
            blocks(&page.codes, |c| html.get(c).cloned().unwrap_or_default())
        );
    }
    Ok(out)
}

#[must_use]
pub fn hero(page: &Page, tag: &str) -> String {
    let brand = page.brand;
    format!(
        r#"<section class="hero"><{tag} {}>{}</{tag}><p class="tag">{}</p><dl class="texts"><dt>{}</dt><dd>{}</dd><dt>{}</dt><dd>{}</dd>{}</dl></section>"#,
        page.sid("title"),
        page.loc(&brand.name),
        page.loc(&brand.tagline),
        page.ui("mission"),
        page.loc(&brand.mission),
        page.ui("vision"),
        page.loc(&brand.vision),
        values(page)
    )
}

/// The values after mission and vision; nothing for a kit without them.
fn values(page: &Page) -> String {
    let family = family_values(page);
    let list = page.brand.values.as_deref().unwrap_or_default();
    if list.is_empty() {
        if family.is_empty() {
            return String::new();
        }
        return format!("<dt>{}</dt><dd>{family}</dd>", page.ui("values"));
    }
    let items: String = list
        .iter()
        .map(|value| {
            format!(
                "<li><strong>{}</strong>: {} {}{}</li>",
                page.loc(&value.word),
                page.loc(&value.line),
                page.loc(&value.behaviour),
                costs(page, value)
            )
        })
        .collect::<Vec<String>>()
        .concat();
    format!(
        "<dt>{}</dt><dd><ul>{items}</ul>{family}</dd>",
        page.ui("values")
    )
}

/// What the value gives up, when the kit says so.
fn costs(page: &Page, value: &CoreValue) -> String {
    match value.costs.as_ref().filter(|c| !c.is_empty()) {
        Some(found) => format!(" <em>{}: {}</em>", page.ui("costs"), page.loc(found)),
        None => String::new(),
    }
}

/// A product kit's pointer to the family brand: its values are implied, never copied into this kit.
fn family_values(page: &Page) -> String {
    match &page.brand.extends {
        Some(extends) => format!(
            r#"<p class="family-values">{} <a href="{}">{}</a></p>"#,
            page.ui("family_values"),
            html_escape(extends),
            html_escape(extends)
        ),
        None => String::new(),
    }
}

static REGION: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r#"<h([23])>|<div class="scroll" tabindex="0" role="region" aria-label="[^"]*">"#)
        .ok()
});

/// Name each scrollable table region by the heading above it (a landmark name must be unique on the page).
#[must_use]
pub fn name_regions(page: &Page, html: &str) -> String {
    let Some(region) = REGION.as_ref() else {
        return html.to_owned();
    };
    let mut count = 0_u32;
    let mut heading = String::new();
    region
        .replace_all(html, |caps: &Captures| {
            if let Some(level) = caps.get(1) {
                count += 1;
                heading = format!("{}h-{count}", page.idp);
                return format!(r#"<h{} id="{heading}">"#, level.as_str());
            }
            if heading.is_empty() {
                return caps[0].to_owned();
            }
            format!(
                r#"<div class="scroll" tabindex="0" role="region" aria-labelledby="{heading}">"#
            )
        })
        .into_owned()
}

/// The small "generated" footer: developer audience only, and only while `book.footer` is on.
#[must_use]
pub fn footer(page: &Page) -> String {
    let book = &page.brand.book;
    if book.audience == Audience::Client || !book.footer {
        return String::new();
    }
    format!(
        "<footer>{} v{}</footer>",
        page.ui("footer"),
        env!("CARGO_PKG_VERSION")
    )
}

fn asset_by_id<'a>(brand: &'a Brand, id: &str) -> Option<&'a Asset> {
    brand.assets.iter().find(|asset| asset.id == id)
}

/// Bytes as KiB, for `{:.1f}`.
fn kib(len: usize) -> f64 {
    f64::from(u32::try_from(len).unwrap_or(u32::MAX)) / 1024.0
}

/// What `add` of `_asset_cards` gets.
struct CardSpec<'a> {
    label: Localized,
    rel: &'a str,
    form: &'a str,
    light: &'a str,
    dark: &'a str,
    size: usize,
    kind: &'a str,
    mono: bool,
}

fn add_card(
    page: &Page,
    css: &mut Vec<String>,
    ink: (&str, &str),
    cards: &mut Vec<String>,
    spec: &CardSpec,
) {
    let names = tiles(css, spec.light, spec.dark, ink);
    let meta = if page.brand.book.audience == Audience::Client {
        html_escape(spec.form)
    } else {
        format!(
            "<code>{}</code> · {} · {} B · {}",
            html_escape(spec.rel),
            html_escape(spec.form),
            spec.size,
            page.ui(spec.kind)
        )
    };
    let note = if spec.mono {
        format!(r#"<p class="meta">{}</p>"#, page.ui("mono_note"))
    } else {
        String::new()
    };
    let rows = tile_row(page, "light", &names.0) + &tile_row(page, "dark", &names.1);
    cards.push(card(&page.loc(&spec.label), &meta, &rows, &note));
}

/// The asset cards, and the size of every file they show (`path` to bytes).
fn asset_cards(
    page: &Page,
    kit: &Path,
    css: &mut Vec<String>,
    texts: &IndexMap<String, String>,
    outlined: &BTreeSet<String>,
) -> Result<(String, BTreeMap<String, usize>), BuildError> {
    let brand = page.brand;
    let (ink_light, ink_dark) = role(brand, "ink");
    let ink = (ink_light.as_str(), ink_dark.as_str());
    let mut sizes = BTreeMap::new();
    let mut cards = Vec::new();
    for asset in &brand.assets {
        let source = asset_text(kit, brand, asset)?;
        let master = lockup::drawn(kit, brand, asset, &source);
        let light = svgtools::recolour(&master, &BTreeMap::new());
        let dark = if asset.dark && asset.form != Form::Mono {
            dark_version(kit, brand, asset, &master)?
        } else {
            light.clone()
        };
        sizes.insert(asset.path.clone(), source.len());
        add_card(
            page,
            css,
            ink,
            &mut cards,
            &CardSpec {
                label: asset.label.clone().unwrap_or_else(|| brand.name.clone()),
                rel: &asset.path,
                form: &name_of(&asset.form),
                light: &light,
                dark: &dark,
                size: source.len(),
                kind: "master",
                mono: asset.form == Form::Mono,
            },
        );
    }
    for record in records_with(brand, |asset| outlined.contains(&asset.id)) {
        // A mark drawn by `mark:` has its card above, as the master.
        if !record.generated
            || record.theme == RecordTheme::Dark
            || brand.made.contains_key(&record.path)
        {
            continue;
        }
        let master_id = if record.id == "favicon" {
            favicon_source(brand).unwrap_or("")
        } else {
            record.id.strip_suffix("-mono").unwrap_or(&record.id)
        };
        let Some(asset) = asset_by_id(brand, master_id) else {
            continue;
        };
        let size = texts.get(&record.path).map_or(0, String::len);
        sizes.insert(record.path.clone(), size);
        if record.animated || record.form == Form::Animated {
            // The generated file is the master plus CSS; its card is the master's.
            continue;
        }
        let source = asset_text(kit, brand, asset)?;
        let mut light =
            svgtools::recolour(&lockup::drawn(kit, brand, asset, &source), &BTreeMap::new());
        let mut dark = dark_version(kit, brand, asset, &light)?;
        if record.form == Form::Mono {
            light = svgtools::to_mono(&light);
            dark.clone_from(&light);
        }
        add_card(
            page,
            css,
            ink,
            &mut cards,
            &CardSpec {
                label: label_of(page, asset, record.form),
                rel: &record.path,
                form: &name_of(&record.form),
                light: &light,
                dark: &dark,
                size,
                kind: "generated",
                mono: record.form == Form::Mono,
            },
        );
    }
    Ok((
        format!(r#"<div class="cards">{}</div>"#, cards.concat()),
        sizes,
    ))
}

fn typography(page: &Page, kit: &Path, css: &mut Vec<String>) -> String {
    let brand = page.brand;
    if page.embed_fonts {
        css.extend(font_faces(brand, |file| {
            let path = locate(kit, &file.path, &brand.family_dirs)?;
            if path.is_file() {
                fonts::data_uri(&path).ok()
            } else {
                None
            }
        }));
    }
    let (count, size) = embedded_size(kit, brand);
    let note = if count > 0 {
        spans(&page.codes, |code| {
            ui(code, "fonts_embedded")
                .unwrap_or_default()
                .replace("{size}", &size_text(count, size))
        })
    } else {
        String::new()
    };
    let mut cards = String::new();
    for (name, font) in &brand.fonts {
        css.push(format!(".fam-{name}{{font-family:{}}}", font_stack(font)));
        let mut samples = String::new();
        for language in &brand.languages {
            let _ = write!(
                samples,
                r#"<p class="sample-l fam-{name}" lang="{}">{}</p>"#,
                language.code,
                html_escape(sample(&language.code))
            );
        }
        let mut weights = String::new();
        for weight in [400, 600, 700] {
            let _ = write!(
                weights,
                r#"<span class="fam-{name}" style="font-weight:{weight}">{} {weight}</span>"#,
                html_escape(&font.family)
            );
        }
        let _ = write!(
            cards,
            r#"<div class="font-card"><h3>{} <code>{}</code></h3><p class="stack">{}: <code>{}</code></p>{samples}<div class="weights">{weights}</div></div>"#,
            html_escape(&font.family),
            html_escape(name),
            page.ui("stack"),
            html_escape(&font_stack(font))
        );
    }
    let note_html = if note.is_empty() {
        String::new()
    } else {
        format!(r#"<p class="stack">{note}</p>"#)
    };
    format!(
        "<section {}><h2>{}</h2>{cards}{note_html}</section>",
        page.sid("type"),
        page.ui("sec_type")
    )
}

/// One animated asset: large `<img>` stage (light and dark), what it is for, how long, and a Replay button.
///
/// The SVG goes in as a data-URI `<img>`, not inline: several animated SVGs in one page would otherwise share class
/// names and keyframes, and an `<img>` keeps its CSS to itself (so the fragment needs no scoping for it).
fn anim_cell(
    page: &Page,
    kit: &Path,
    asset: &Asset,
    text: &str,
    outlined: &BTreeSet<String>,
) -> Result<String, BuildError> {
    let brand = page.brand;
    let no_swaps = BTreeMap::new();
    let light = svgtools::recolour(text, &no_swaps);
    let dark = if !asset.dark {
        light.clone()
    } else if let Some(dark_path) = asset.dark_path.as_deref().filter(|path| !path.is_empty()) {
        let source = read_master(kit, brand, dark_path)?;
        let source = match &asset.animation {
            Some(spec) => crate::animation::render(&source, spec).map_err(|e| svg_error(&e))?,
            None => source,
        };
        svgtools::recolour(&source, &no_swaps)
    } else {
        dark_version(kit, brand, asset, &light)?
    };
    let root = svgtools::parse(&light).map_err(|e| svg_error(&e))?;
    let wide = svgtools::view_box(&root).is_some_and(|b| b[2] > 1.5 * b[3]);
    let loops = light.contains("infinite");
    let label = asset.label.as_ref().unwrap_or(&brand.name);
    let images = format!(
        r#"<img class="on-light" alt="" src="{}"><img class="on-dark" alt="" src="{}">"#,
        data_uri(&light),
        data_uri(&dark)
    );
    let kind = page.ui(if loops { "anim_loops" } else { "anim_once" });
    let note = asset
        .note
        .as_ref()
        .filter(|texts| !texts.is_empty())
        .map_or_else(String::new, |texts| format!("<p>{}</p>", page.loc(texts)));
    let built = built_path(asset, outlined.contains(&asset.id));
    let name = html_escape(
        Path::new(&built)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(""),
    );
    let meta = format!(
        r#"<p class="meta">{kind} · <code>{name}</code> · {:.1} KB</p>"#,
        kib(light.len())
    );
    let sr = format!(r#"<span class="sr">: {}</span>"#, page.loc(label));
    let mut button = format!(
        r#"<button type="button" class="btn replay">{}{sr}</button>"#,
        page.ui("replay")
    );
    if !loops {
        // An endless animation has nothing to loop.
        let _ = write!(
            button,
            r#" <button type="button" class="btn loop" aria-pressed="false">{}{sr}</button>"#,
            page.ui("loop")
        );
    }
    let actions = if page.scripted {
        format!("<div class='anim-actions'>{button}</div>")
    } else {
        String::new()
    };
    let classes = format!(
        "anim-cell{}{}",
        if wide { " is-wide" } else { "" },
        if loops { " is-loop" } else { "" }
    );
    Ok(format!(
        r#"<figure class="{classes}"><div class="anim-stage">{images}</div><figcaption><h3>{}</h3>{note}{meta}{actions}</figcaption></figure>"#,
        page.loc(label)
    ))
}

/// The replay script (`templates/anim.js`) when the page has animation cells; it goes after them.
#[must_use]
pub fn anim_script(html: &str) -> String {
    if html.contains(r#"class="anim-cell"#) {
        format!("<script>{ANIM_JS}</script>")
    } else {
        String::new()
    }
}

/// The animation section: every animated asset in its own large cell, replayed by a button or when scrolled to.
fn animation_section(
    page: &Page,
    kit: &Path,
    texts: &IndexMap<String, String>,
    outlined: &BTreeSet<String>,
) -> Result<String, BuildError> {
    let mut cells = String::new();
    for asset in page.brand.assets.iter().filter(|asset| is_animated(asset)) {
        let built = built_path(asset, outlined.contains(&asset.id));
        let text = match texts.get(&built).filter(|text| !text.is_empty()) {
            Some(text) => text.clone(),
            None => read_master(kit, page.brand, &asset.path)?,
        };
        cells.push_str(&anim_cell(page, kit, asset, &text, outlined)?);
    }
    if cells.is_empty() {
        return Ok(String::new());
    }
    Ok(format!(
        r#"<section {}><h2>{}</h2><p class="legend">{}</p><div class="anim-grid">{cells}</div><p class="meta motion-note">{}</p></section>"#,
        page.sid("animation"),
        page.ui("sec_anim"),
        page.ui("anim_legend"),
        page.ui("motion_note")
    ))
}

fn resolver(page: &Page, outlined: &BTreeSet<String>) -> String {
    let items = records_with(page.brand, |asset| outlined.contains(&asset.id));
    let combos = [
        (16, Theme::Light, false),
        (64, Theme::Light, false),
        (64, Theme::Dark, false),
        (64, Theme::Dark, true),
    ];
    let mut head = String::new();
    for (size, theme, is_reduced) in &combos {
        let reduced = if *is_reduced {
            format!(", {}", page.ui("reduced"))
        } else {
            String::new()
        };
        let _ = write!(
            head,
            "<th>{size} px, {}{reduced}</th>",
            page.ui(&name_of(theme))
        );
    }
    let mut rows = String::new();
    for name in RESOLVE_FORMS {
        let mut cells = String::new();
        for (size, theme, reduced) in combos {
            let picked = parse_form(name).and_then(|form| {
                resolve(
                    &items,
                    Request {
                        form,
                        size,
                        theme: Some(theme),
                        reduced_motion: reduced,
                    },
                )
            });
            match picked {
                Some((record, _)) => {
                    let _ = write!(cells, "<td><code>{}</code></td>", html_escape(&record.path));
                }
                None => {
                    let _ = write!(cells, "<td>{}</td>", page.ui("nothing"));
                }
            }
        }
        let _ = write!(
            rows,
            r#"<tr><th scope="row"><code>{name}</code></th>{cells}</tr>"#
        );
    }
    format!(
        r#"<section {}><h2>{}</h2><p class="legend">{}</p>{}</section>"#,
        page.sid("resolve"),
        page.ui("sec_resolve"),
        page.ui("resolve_legend"),
        Page::scroll(&format!(
            "<table><thead><tr><th>{}</th>{head}</tr></thead><tbody>{rows}</tbody></table>",
            page.ui("form")
        ))
    )
}

fn files(page: &Page, sizes: &BTreeMap<String, usize>, outlined: &BTreeSet<String>) -> String {
    let mut rows = String::new();
    for record in records_with(page.brand, |asset| outlined.contains(&asset.id)) {
        let kind = if record.generated {
            "generated"
        } else {
            "master"
        };
        let _ = write!(
            rows,
            r#"<tr><td><code>{}</code></td><td>{}</td><td>{}</td><td>{}</td><td class="num">{}</td></tr>"#,
            html_escape(&record.path),
            html_escape(&name_of(&record.form)),
            html_escape(&name_of(&record.theme)),
            page.ui(kind),
            sizes.get(&record.path).copied().unwrap_or(0)
        );
    }
    let mut head = String::new();
    for key in ["path", "form", "theme_col", "master", "bytes"] {
        let _ = write!(head, "<th>{}</th>", page.ui(key));
    }
    format!(
        "<section {}><h2>{}</h2>{}</section>",
        page.sid("files"),
        page.ui("sec_files"),
        Page::scroll(&format!(
            "<table><thead><tr>{head}</tr></thead><tbody>{rows}</tbody></table>"
        ))
    )
}

fn mark_pair(page: &Page, kit: &Path, asset_id: &str, attrs: &str) -> Result<String, BuildError> {
    let brand = page.brand;
    let asset = asset_by_id(brand, asset_id)
        .or_else(|| brand.assets.first())
        .ok_or_else(|| BuildError("the brand has no assets".to_owned()))?;
    let light = svgtools::recolour(&asset_text(kit, brand, asset)?, &BTreeMap::new());
    let dark = if asset.dark {
        dark_version(kit, brand, asset, &light)?
    } else {
        light.clone()
    };
    Ok(format!(
        r#"<span class="on-light"><img src="{}" alt="" {attrs}></span><span class="on-dark"><img src="{}" alt="" {attrs}></span>"#,
        data_uri(&light),
        data_uri(&dark)
    ))
}

fn usage(page: &Page, kit: &Path) -> Result<String, BuildError> {
    let Some(usage) = &page.brand.book.usage else {
        return Ok(String::new());
    };
    let mut parts = String::new();
    if let Some(space) = &usage.clear_space {
        let width = 96.0;
        let pad = format!("{:.0}", space.fraction * width);
        let note = space
            .note
            .as_ref()
            .filter(|texts| !texts.is_empty())
            .map_or_else(String::new, |texts| format!("<p>{}</p>", page.loc(texts)));
        let _ = write!(
            parts,
            r#"<h3>{}</h3><div class="cs-wrap"><div class="cs" style="padding:{pad}px">{}</div>{note}</div>"#,
            page.ui("clear_space"),
            mark_pair(page, kit, &space.asset, "width=96")?
        );
    }
    if !usage.min_sizes.is_empty() {
        let mut figs = String::new();
        for min in &usage.min_sizes {
            let mm = min
                .mm
                .filter(|mm| *mm != 0.0)
                .map_or_else(String::new, |mm| format!(" · {} mm", short_number(mm)));
            let note = min
                .note
                .as_ref()
                .filter(|texts| !texts.is_empty())
                .map_or_else(String::new, |texts| format!(" · {}", page.loc(texts)));
            let _ = write!(
                figs,
                "<figure>{}<figcaption>{} px{mm}{note}</figcaption></figure>",
                mark_pair(
                    page,
                    kit,
                    &min.asset,
                    &format!("width={} height={}", min.px, min.px)
                )?,
                min.px
            );
        }
        let _ = write!(
            parts,
            r#"<h3>{}</h3><div class="minrow">{figs}</div>"#,
            page.ui("min_size")
        );
    }
    if !usage.rules.is_empty() {
        let mut figs = String::new();
        for rule in &usage.rules {
            let kind = name_of(&rule.kind);
            let background = rule
                .background
                .as_deref()
                .filter(|name| !name.is_empty())
                .map_or_else(String::new, |name| {
                    format!(r#" style="background:var(--bk-{name})""#)
                });
            let _ = write!(
                figs,
                r#"<figure class="rule-{kind}"><div class="ex ex-{}"{background}>{}</div><figcaption><strong>{}</strong> {}</figcaption></figure>"#,
                name_of(&rule.treatment),
                mark_pair(page, kit, &rule.asset, "")?,
                page.ui(&kind),
                page.loc(&rule.text)
            );
        }
        let _ = write!(parts, r#"<div class="rules">{figs}</div>"#);
    }
    Ok(format!(
        "<section {}><h2>{}</h2>{parts}</section>",
        page.sid("usage"),
        page.ui("sec_usage")
    ))
}

/// `mimetypes.guess_type` for the file types a kit offers for download.
fn mime_of(rel: &str) -> &'static str {
    let extension = rel
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_lowercase())
        .unwrap_or_default();
    match extension.as_str() {
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/vnd.microsoft.icon",
        "json" => "application/json",
        "css" => "text/css",
        "csv" => "text/csv",
        "md" => "text/markdown",
        "txt" => "text/plain",
        "html" | "htm" => "text/html",
        "js" => "text/javascript",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        _ => "application/octet-stream",
    }
}

fn download_href(kit: &Path, rel: &str, family_dirs: &[String], inline: bool) -> Option<String> {
    let target = locate(kit, rel, family_dirs)?;
    if !target.is_file() {
        return None;
    }
    if !inline {
        return Some(
            rel.strip_prefix("generated/")
                .map_or_else(|| format!("../{rel}"), str::to_owned),
        );
    }
    let data = fs::read(&target).ok()?;
    if data.len() > MAX_INLINE_DOWNLOAD {
        return None;
    }
    Some(format!(
        "data:{};base64,{}",
        mime_of(rel),
        STANDARD.encode(data)
    ))
}

fn downloads(page: &Page, kit: &Path, inline: bool) -> String {
    let mut items = String::new();
    for download in &page.brand.book.downloads {
        let Some(href) = download_href(kit, &download.path, &page.brand.family_dirs, inline) else {
            continue;
        };
        let name = html_escape(
            Path::new(&download.path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(""),
        );
        let _ = write!(
            items,
            r#"<li><a href="{}" download="{name}">{}<code>{name}</code></a></li>"#,
            html_escape(&href),
            page.loc(&download.label)
        );
    }
    if items.is_empty() {
        return String::new();
    }
    format!(
        r#"<section {}><h2>{}</h2><ul class="dlist">{items}</ul></section>"#,
        page.sid("downloads"),
        page.ui("sec_downloads")
    )
}

fn sections_html(
    page: &Page,
    kit: &Path,
    css: &mut Vec<String>,
    hero_tag: &str,
    standalone: bool,
) -> Result<String, BuildError> {
    let brand = page.brand;
    let texts = plan(kit, brand)?.texts;
    let outlined = outlined_ids(kit, brand);
    let (cards, sizes) = asset_cards(page, kit, css, &texts, &outlined)?;
    let assets = format!(
        r#"<section {}><h2>{}</h2><p class="legend">{}</p>{cards}</section>"#,
        page.sid("assets"),
        page.ui("sec_assets"),
        page.ui("assets_legend")
    );
    let mut out = hero(page, hero_tag);
    out.push_str(&story(page));
    out.push_str(&candidates(page));
    out.push_str(&assets);
    out.push_str(&animation_section(page, kit, &texts, &outlined)?);
    out.push_str(&usage(page, kit)?);
    out.push_str(&colour_tables(page, css));
    out.push_str(&typography(page, kit, css));
    out.push_str(&voice(page));
    out.push_str(&custom_sections(page, kit).map_err(|e| svg_error(&e))?);
    out.push_str(&downloads(page, kit, !standalone));
    out.push_str(&legal(page));
    if brand.book.audience != Audience::Client {
        out.push_str(&resolver(page, &outlined));
        if page.files_section {
            out.push_str(&files(page, &sizes, &outlined));
        }
    }
    Ok(out)
}

/// The page body sections, with every scrollable table named by the heading above it.
fn sections(
    page: &Page,
    kit: &Path,
    css: &mut Vec<String>,
    hero_tag: &str,
    standalone: bool,
) -> Result<String, BuildError> {
    Ok(name_regions(
        page,
        &sections_html(page, kit, css, hero_tag, standalone)?,
    ))
}

/// The mark in the page's header, light and dark; the name when the kit has no asset.
fn header_logo(brand: &Brand, kit: &Path, name: &str) -> Result<String, BuildError> {
    let Some(asset) = asset_by_id(brand, "mark").or_else(|| brand.assets.first()) else {
        return Ok(format!("<strong>{}</strong>", html_escape(name)));
    };
    let logo = svgtools::recolour(
        &lockup::drawn(kit, brand, asset, &asset_text(kit, brand, asset)?),
        &BTreeMap::new(),
    );
    let logo_dark = if asset.dark && asset.form != Form::Mono {
        dark_version(kit, brand, asset, &logo)?
    } else {
        logo.clone()
    };
    Ok(format!(
        r#"<img class="on-light" src="{}" alt="{alt}"><img class="on-dark" src="{}" alt="{alt}">"#,
        data_uri(&logo),
        data_uri(&logo_dark),
        alt = html_escape(name),
    ))
}

/// The whole page as a string. Reads the masters, writes nothing.
///
/// # Errors
///
/// A master, section file or variant that cannot be read or drawn.
pub fn render_preview(kit: &Path, brand: &Brand) -> Result<String, BuildError> {
    let page = Page::new(brand, "");
    let codes = &page.codes;
    let mut css: Vec<String> = Vec::new();
    let name_default = of(&brand.name, &brand.default_language);
    let header_logo = header_logo(brand, kit, name_default)?;
    let controls = format!(
        "{}{}{}",
        language_menu(&page),
        theme_menu(&page),
        print_button(&page)
    );
    let footer = footer(&page);
    let mut body_sections = sections(&page, kit, &mut css, "h1", true)?;
    let with_dev = devtab::tab_visible(brand);
    if with_dev {
        let (ink_light, ink_dark) = role(brand, "ink");
        css.push(format!(
            ".dv-light{{color:{ink_light}}}.dv-dark{{color:{ink_dark}}}"
        ));
        body_sections = format!(
            r#"{}<div role="tabpanel" id="panel-brand" class="tabpanel" aria-labelledby="tab-brand">{body_sections}</div>{}{}"#,
            devtab::tablist(&page),
            devtab::development_panel(&page, kit)?,
            devtab::NOSCRIPT
        );
    }
    let mut body = format!(
        r##"<a class="skip" href="#main">{}</a><header class="bar"><div class="bar-inner"><div class="brand">{header_logo}<span>{}</span></div><div class="controls">{controls}</div></div></header><main id="main">{body_sections}</main>{footer}"##,
        page.ui("skip"),
        page.ui("page_title")
    );
    let script = anim_script(&body);
    body.push_str(&script);
    let langs = format!(
        "[{}]",
        codes
            .iter()
            .map(|code| json_string(code))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let script = PREVIEW_JS
        .replace("__LANGS__", &langs)
        .replace("__DEFAULT__", &json_string(&brand.default_language))
        .replace("__DEV__", if with_dev { "true" } else { "false" });
    let style = format!(
        "{}{}{PREVIEW_CSS}{}",
        theme_css(brand),
        visibility_css(codes),
        css.concat()
    );
    let title = ui(&brand.default_language, "page_title").unwrap_or_default();
    Ok(format!(
        "<!doctype html>\n<html lang=\"{}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><meta name=\"color-scheme\" content=\"light dark\"><title>{} · {}</title><style>{style}</style><script>{script}</script></head><body>{body}</body></html>\n",
        html_escape(&brand.default_language),
        html_escape(name_default),
        html_escape(title)
    ))
}

/// The brand book as one `<section class="bk-book">` for another document: scoped CSS, no script, no switchers.
///
/// The host picks the language with `[lang_attr]` and the theme with `[theme_attr]` on the root element (or the
/// system preference when that attribute is absent). Text is rendered for every language.
///
/// # Errors
///
/// An attribute name that is not one, or a kit that cannot be rendered.
pub fn render_fragment(
    kit: &Path,
    brand: &Brand,
    lang_attr: &str,
    theme_attr: &str,
) -> Result<String, RenderError> {
    let page = Page::new(brand, "bk-");
    let (inner, style) = fragment_parts(kit, &page, lang_attr, theme_attr, 0)?;
    Ok(format!(
        "<section class=\"bk-book\" aria-labelledby=\"bk-title\"><style>{style}</style>{inner}{}</section>\n",
        anim_script(&inner)
    ))
}

static ATTR: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"^[A-Za-z_][\w:.-]*\n?$").ok());
static HTML_HEADING: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"<(/?)h([1-6])([\s>])").ok());

fn deeper(level: u32, by: u32) -> u32 {
    (level + by).min(6)
}

/// Every `hN` word of a stylesheet moved `by` levels down (Python: `(?<![\w-])h([1-6])(?![\w-])`).
fn deeper_css(css: &str, by: u32) -> String {
    let chars: Vec<char> = css.chars().collect();
    let word = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
    let mut out = String::new();
    let mut at = 0;
    while at < chars.len() {
        let level = chars
            .get(at + 1)
            .and_then(|c| c.to_digit(10))
            .filter(|n| (1..=6).contains(n));
        let before_ok = at == 0 || chars.get(at - 1).is_none_or(|c| !word(*c));
        let after_ok = chars.get(at + 2).is_none_or(|c| !word(*c));
        match level {
            Some(level) if chars[at] == 'h' && before_ok && after_ok => {
                let _ = write!(out, "h{}", deeper(level, by));
                at += 2;
            }
            _ => {
                out.push(chars[at]);
                at += 1;
            }
        }
    }
    out
}

/// (inner HTML with the footer, scoped CSS) of the fragment; ids and in-page links carry `page.idp`.
///
/// `heading_shift` moves every heading that many levels down (capped at h6), in the HTML and the template CSS alike.
///
/// # Errors
///
/// An attribute name that is not one, or a kit that cannot be rendered.
pub fn fragment_parts(
    kit: &Path,
    page: &Page,
    lang_attr: &str,
    theme_attr: &str,
    heading_shift: u32,
) -> Result<(String, String), RenderError> {
    for name in [lang_attr, theme_attr] {
        if !ATTR.as_ref().is_some_and(|re| re.is_match(name)) {
            return Err(RenderError::Usage(format!(
                "not an attribute name: {}",
                py_repr(name)
            )));
        }
    }
    let brand = page.brand;
    let mut css: Vec<String> = Vec::new();
    let mut inner = sections(page, kit, &mut css, "h2", false)?
        .replace("href=\"#", &format!("href=\"#{}", page.idp));
    let mut base = strip_comments(PREVIEW_CSS).replace("[data-theme", &format!("[{theme_attr}"));
    if heading_shift > 0 {
        if let Some(re) = HTML_HEADING.as_ref() {
            inner = re
                .replace_all(&inner, |caps: &Captures| {
                    let level = caps[2].parse().unwrap_or(1);
                    format!("<{}h{}{}", &caps[1], deeper(level, heading_shift), &caps[3])
                })
                .into_owned();
        }
        base = deeper_css(&base, heading_shift);
    }
    let style = format!(
        "{}{}{}{}",
        theme_css_scoped(brand, theme_attr),
        visibility_css_scoped(brand, lang_attr),
        scope_css(&base, FRAGMENT_ROOT),
        scope_css(&css.concat(), FRAGMENT_ROOT)
    );
    inner.push_str(&footer(page));
    Ok((inner, style))
}
