//! The brand book's "Explorations" tab: items with status, variants side by side on light and dark, comments.
//!
//! Port of `src/brandforge/devtab.py`. Everything is data from `brand.yaml` (`development:`); the page stays one
//! static file. Variants use the same building blocks as the asset cells (`read_master`, `dark_version`,
//! `svgtools::recolour`, data-URI `<img>`s), so an animated SVG plays inside its image and keeps its own
//! `prefers-reduced-motion` guard. A PNG or JPG variant is embedded as it is, the same on both backgrounds.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use crate::banner::html_escape as escape;
use crate::build::{BuildError, dark_version, read_master};
use crate::fonts::locate;
use crate::model::{
    Asset, Audience, Brand, CommentBody, DevComment, DevItem, DevKind, DevStatus, DevVariant, Form,
};
use crate::preview::{Page, data_uri};
use crate::preview_text::{table, ui};
use crate::svgtools::{is_animated, recolour};

/// The kinds in the order the filter lists them (`DEV_KINDS`).
const KINDS: [DevKind; 8] = [
    DevKind::Name,
    DevKind::Mark,
    DevKind::Lockup,
    DevKind::Colour,
    DevKind::Type,
    DevKind::Image,
    DevKind::Animation,
    DevKind::Copy,
];

/// The statuses in the order the groups are listed (`DEV_STATUSES`).
const STATUSES: [DevStatus; 5] = [
    DevStatus::Idea,
    DevStatus::Exploring,
    DevStatus::Candidate,
    DevStatus::Chosen,
    DevStatus::Rejected,
];

/// The script-free page shows both panels and hides the tablist.
pub const NOSCRIPT: &str = "<noscript><style>#panel-dev{display:block!important}.tabs{display:none!important}</style></noscript>";

const fn kind_name(kind: DevKind) -> &'static str {
    match kind {
        DevKind::Name => "name",
        DevKind::Mark => "mark",
        DevKind::Lockup => "lockup",
        DevKind::Colour => "colour",
        DevKind::Type => "type",
        DevKind::Image => "image",
        DevKind::Animation => "animation",
        DevKind::Copy => "copy",
    }
}

const fn status_name(status: DevStatus) -> &'static str {
    match status {
        DevStatus::Idea => "idea",
        DevStatus::Exploring => "exploring",
        DevStatus::Candidate => "candidate",
        DevStatus::Chosen => "chosen",
        DevStatus::Rejected => "rejected",
    }
}

const fn status_mark(status: DevStatus) -> &'static str {
    match status {
        DevStatus::Idea => "?",
        DevStatus::Exploring => "\u{2026}",
        DevStatus::Candidate => "\u{25c7}",
        DevStatus::Chosen => "\u{2713}",
        DevStatus::Rejected => "\u{2717}",
    }
}

/// The tab exists when `development:` does, and a client book shows it only on request.
#[must_use]
pub fn tab_visible(brand: &Brand) -> bool {
    if brand.development.is_none() {
        return false;
    }
    brand.book.audience != Audience::Client || brand.book.show_development
}

/// An interface string in the default language, escaped, for an attribute (which cannot hold the language spans).
fn plain(page: &Page, key: &str) -> String {
    let text = table(&page.brand.default_language)
        .iter()
        .find(|(name, _)| *name == key)
        .map(|(_, text)| *text)
        .unwrap_or_default();
    escape(text)
}

/// The tab or section name: `book.development_label` per language when the kit sets it, else the interface string.
fn label(page: &Page, key: &str) -> String {
    let Some(custom) = page
        .brand
        .book
        .development_label
        .as_ref()
        .filter(|texts| !texts.is_empty())
    else {
        return page.ui(key);
    };
    let texts = page
        .codes
        .iter()
        .map(|code| {
            let text = custom
                .get(*code)
                .filter(|text| !text.is_empty())
                .map_or_else(
                    || ui(code, key).unwrap_or_default().to_owned(),
                    Clone::clone,
                );
            ((*code).to_owned(), text)
        })
        .collect();
    page.loc(&texts)
}

/// The two tabs. Without script the stylesheet in `<noscript>` shows both panels and hides the tablist.
#[must_use]
pub fn tablist(page: &Page) -> String {
    format!(
        r#"<div class="tabs" role="tablist" aria-label="{}"><button type="button" role="tab" id="tab-brand" class="tab" data-tab="brand" aria-controls="panel-brand" aria-selected="true" tabindex="0">{}</button><button type="button" role="tab" id="tab-dev" class="tab" data-tab="dev" aria-controls="panel-dev" aria-selected="false" tabindex="-1">{}</button></div>"#,
        plain(page, "tabs_label"),
        page.ui("tab_brand"),
        label(page, "tab_dev")
    )
}

/// The MIME type a raster variant's name promises (`.png`, `.jpg`, `.jpeg`, any case), `None` for any other name.
#[must_use]
pub fn raster_mime(path: &str) -> Option<&'static str> {
    let extension = Path::new(path).extension()?.to_str()?;
    match extension.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        _ => None,
    }
}

/// Whether `bytes` start as a file of the `mime` type does, so a renamed file is never embedded as an image.
#[must_use]
pub fn is_raster(mime: &str, bytes: &[u8]) -> bool {
    let magic: &[u8] = if mime == "image/png" {
        b"\x89PNG\r\n\x1a\n"
    } else {
        b"\xff\xd8\xff"
    };
    bytes.starts_with(magic)
}

/// A raster variant as a `data:` URI. Unlike an SVG it has no dark version: both backgrounds show the same picture.
fn raster_uri(page: &Page, kit: &Path, path: &str, mime: &str) -> Result<String, BuildError> {
    let target = locate(kit, path, &page.brand.family_dirs)
        .ok_or_else(|| BuildError(format!("variant path {path} leaves the kit directory")))?;
    let bytes = std::fs::read(target)
        .map_err(|error| BuildError(format!("cannot read variant {path}: {error}")))?;
    if !is_raster(mime, &bytes) {
        return Err(BuildError(format!("variant {path} is not an {mime} file")));
    }
    Ok(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}

/// One variant on one background: the image, the swatches, or the text. `light` and `dark` are image URIs.
fn panel(variant: &DevVariant, theme: &str, light: &str, dark: &str) -> String {
    let body = if variant.path.is_some() {
        let source = if theme == "light" { light } else { dark };
        format!(r#"<img src="{source}" alt="{}">"#, escape(&variant.label))
    } else if let Some(colours) = &variant.colours {
        let mut list = String::from(r#"<ul class="dv-swatches">"#);
        for (name, hex) in colours {
            let _ = write!(
                list,
                r#"<li><span class="dv-sw" style="background:{}"></span><code>{}</code> {}</li>"#,
                escape(hex),
                escape(name),
                escape(&hex.to_uppercase())
            );
        }
        list.push_str("</ul>");
        list
    } else {
        format!(
            r#"<p class="dv-sample">{}</p>"#,
            escape(variant.text.as_deref().unwrap_or(""))
        )
    };
    format!(r#"<div class="dv-panel dv-{theme}">{body}</div>"#)
}

fn variant_html(
    page: &Page,
    kit: &Path,
    item: &DevItem,
    variant: &DevVariant,
) -> Result<String, BuildError> {
    let mut light = String::new();
    let mut dark = String::new();
    let mut moves = false;
    let path = variant.path.as_deref();
    if let Some((path, mime)) = path.and_then(|p| Some((p, raster_mime(p)?))) {
        light = raster_uri(page, kit, path, mime)?;
        dark.clone_from(&light);
    } else if let Some(path) = path {
        let master = read_master(kit, page.brand, path)?;
        let svg = recolour(&master, &BTreeMap::new());
        moves = is_animated(&svg);
        let asset = Asset {
            id: "dev-variant".to_owned(),
            form: Form::Still,
            path: path.to_owned(),
            label: None,
            note: None,
            animated: false,
            animation: None,
            dark: true,
            dark_path: None,
            colour_map: indexmap::IndexMap::new(),
            accept_dark_look: false,
            mono: None,
            max_bytes: None,
            safe_radius: None,
        };
        dark = data_uri(&dark_version(kit, page.brand, &asset, &svg)?);
        light = data_uri(&svg);
    }
    let picked = item.pick.as_deref() == Some(variant.id.as_str());
    let badge = if picked {
        format!(
            r#" <span class="badge" data-mark="{}">{}</span>"#,
            status_mark(DevStatus::Chosen),
            page.ui("picked")
        )
    } else {
        String::new()
    };
    let mut panels = String::new();
    for theme in ["light", "dark"] {
        let _ = write!(
            panels,
            r#"<div><p class="row-title">{}</p>{}</div>"#,
            page.ui(if theme == "light" {
                "on_light"
            } else {
                "on_dark"
            }),
            panel(variant, theme, &light, &dark)
        );
    }
    let classes = if picked {
        "dv-variant is-picked"
    } else {
        "dv-variant"
    };
    let animated = if moves { " data-animated" } else { "" };
    Ok(format!(
        r#"<figure class="{classes}" data-variant="{}"{animated}><div class="dv-pair">{panels}</div><figcaption><strong>{}</strong>{badge}<span class="meta">{} · <time datetime="{}">{}</time></span></figcaption></figure>"#,
        escape(&variant.id),
        escape(&variant.label),
        escape(&variant.author),
        escape(&variant.date),
        escape(&variant.date)
    ))
}

fn comment_html(page: &Page, item: &DevItem, index: usize, comment: &DevComment) -> String {
    let text = match &comment.text {
        CommentBody::PerLanguage(texts) => page.loc(texts),
        CommentBody::One(text) => escape(text),
    };
    let mut reply = String::new();
    let reply_to = comment.reply_to.as_deref();
    if let Some(wanted) = reply_to {
        let target = item
            .comments
            .iter()
            .position(|c| c.id.as_deref() == Some(wanted));
        if let Some(target) = target {
            let _ = write!(
                reply,
                r##" · <a href="#dc-{}-{target}">{} {}</a>"##,
                escape(&item.id),
                page.ui("reply_to"),
                escape(&item.comments[target].author)
            );
        }
    }
    let is_reply = if reply_to.is_some_and(|r| !r.is_empty()) {
        " is-reply"
    } else {
        ""
    };
    format!(
        r#"<li id="dc-{}-{index}" class="dv-comment{is_reply}"><p class="meta"><strong>{}</strong> · <time datetime="{}">{}</time>{reply}</p><p class="dv-text">{text}</p></li>"#,
        escape(&item.id),
        escape(&comment.author),
        escape(&comment.date),
        escape(&comment.date)
    )
}

fn item_html(page: &Page, kit: &Path, item: &DevItem) -> Result<String, BuildError> {
    let uid = format!("dv-{}", escape(&item.id));
    let mut became = String::new();
    if let Some(target) = &item.became {
        let name = page
            .brand
            .assets
            .iter()
            .find(|a| &a.id == target)
            .map_or_else(
                || escape(target),
                |asset| page.loc(asset.label.as_ref().unwrap_or(&page.brand.name)),
            );
        became = format!(
            r#"<p class="meta">{}: {name} (<code>{}</code>)</p>"#,
            page.ui("became"),
            escape(target)
        );
    }
    let mut variants = String::new();
    for variant in &item.variants {
        variants.push_str(&variant_html(page, kit, item, variant)?);
    }
    let variants_html = if variants.is_empty() {
        format!(r#"<p class="meta">{}</p>"#, page.ui("no_variants"))
    } else {
        format!(
            r#"<div class="dv-variants" role="group" aria-labelledby="{uid}-v">{variants}</div>"#
        )
    };
    let comments: String = item
        .comments
        .iter()
        .enumerate()
        .map(|(index, comment)| comment_html(page, item, index, comment))
        .collect();
    let comments_html = if comments.is_empty() {
        format!(r#"<p class="meta">{}</p>"#, page.ui("no_comments"))
    } else {
        format!(r#"<ol class="dv-comments" aria-labelledby="{uid}-c">{comments}</ol>"#)
    };
    Ok(format!(
        r#"<article class="dv-item" id="{uid}" data-kind="{}" data-status="{}" aria-labelledby="{uid}-t"><h4 id="{uid}-t">{}</h4><p class="meta"><span class="badge" data-mark="{}">{}</span> <span class="badge">{}</span></p>{became}<h5 id="{uid}-v">{} ({})</h5>{variants_html}<h5 id="{uid}-c">{} ({})</h5>{comments_html}</article>"#,
        kind_name(item.kind),
        status_name(item.status),
        page.loc(&item.title),
        status_mark(item.status),
        page.ui(&format!("status_{}", status_name(item.status))),
        page.ui(&format!("kind_{}", kind_name(item.kind))),
        page.ui("variants"),
        item.variants.len(),
        page.ui("comments"),
        item.comments.len()
    ))
}

fn chips(page: &Page, group: &str, values: &[&str]) -> String {
    let mut body = String::new();
    for value in values {
        let _ = write!(
            body,
            r#"<button type="button" class="chip" aria-pressed="false" data-filter="{group}" data-value="{value}">{}</button>"#,
            page.ui(&format!("{group}_{value}"))
        );
    }
    format!(
        r#"<div class="dv-chips" role="group" aria-label="{}">{body}</div>"#,
        plain(page, &format!("filter_{group}"))
    )
}

/// The whole tab panel: legend, filters, items grouped by status.
///
/// # Errors
///
/// A variant's SVG cannot be read.
pub fn development_panel(page: &Page, kit: &Path) -> Result<String, BuildError> {
    let Some(development) = &page.brand.development else {
        return Ok(String::new());
    };
    let items = &development.items;
    let kinds: Vec<&str> = KINDS
        .iter()
        .filter(|k| items.iter().any(|i| i.kind == **k))
        .map(|k| kind_name(*k))
        .collect();
    let statuses: Vec<DevStatus> = STATUSES
        .iter()
        .copied()
        .filter(|s| items.iter().any(|i| i.status == *s))
        .collect();
    let mut groups = String::new();
    for status in &statuses {
        let members: Vec<&DevItem> = items.iter().filter(|i| i.status == *status).collect();
        let mut body = String::new();
        for member in &members {
            body.push_str(&item_html(page, kit, member)?);
        }
        let name = status_name(*status);
        let _ = write!(
            groups,
            r#"<section class="dv-group" data-status="{name}"><h3>{} (<span class="dv-count">{}</span>)</h3>{body}</section>"#,
            page.ui(&format!("status_{name}")),
            members.len(),
        );
    }
    let status_names: Vec<&str> = statuses.iter().map(|s| status_name(*s)).collect();
    let filters = format!(
        r#"<div class="dv-filter" hidden><p class="meta">{}</p>{}<p class="meta">{}</p>{}<p class="meta" role="status"><span class="dv-n">{n}</span> / {n} {}</p></div>"#,
        page.ui("filter_kind"),
        chips(page, "kind", &kinds),
        page.ui("filter_status"),
        chips(page, "status", &status_names),
        page.ui("shown"),
        n = items.len()
    );
    Ok(format!(
        r#"<div role="tabpanel" id="panel-dev" class="tabpanel" aria-labelledby="tab-dev"><section id="dev"><h2>{}</h2><p class="legend">{}</p>{filters}{groups}</section></div>"#,
        label(page, "sec_dev"),
        page.ui("dev_legend")
    ))
}
