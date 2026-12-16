//! The brand book page, the parts that are pure functions of the model (and of kit files they read).
//!
//! Port of the page-assembly half of `src/brandforge/preview.py`; `tests/parity_book_page.rs` compares each function
//! with what the Python reference computes. Left in Python for now (they need `build`, `scope`, `devtab` or the
//! packaged templates): `_asset_cards`, `_anim_cell`, `_anim_script`, `_animation`, `_mark_pair`, `_usage`,
//! `_typography`, `_downloads`, `_resolver`, `_files`, `_sections_html`, `render_preview`, `render_fragment` and
//! `fragment_parts`.

use std::collections::HashSet;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::Path;
use std::sync::LazyLock;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use regex::{Captures, Regex};
use serde::Serialize;

use crate::banner::html_escape;
use crate::booktext;
use crate::colour::{ContrastRow, CvdRow, contrast_rows, cvd_rows};
use crate::model::{Asset, Audience, Brand, CoreValue, Form, Localized};
use crate::preview_text::{english, ui};
use crate::text::{py_float, short_number};
use crate::tokens::font_stack;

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
}

impl<'a> Page<'a> {
    #[must_use]
    pub fn new(brand: &'a Brand, idp: &str) -> Self {
        Self {
            brand,
            codes: brand.languages.iter().map(|l| l.code.as_str()).collect(),
            idp: idp.to_owned(),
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
            let path = kit.join(rel);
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
