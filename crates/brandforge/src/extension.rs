//! Browser extension (Manifest V3) icons: the store and toolbar sizes, action states, and a manifest fragment.
//!
//! Port of `src/brandforge/extension.py`; `tests/parity_build.rs` compares the files `build` writes with the ones the
//! Python reference writes. Every icon draws the mark on a rounded plate in the app-icon background colour
//! (`icons.background_role`), so a mark that is too dark for a dark toolbar (or too light for a light one) still has
//! an edge that stands out. The 128 px icon keeps the store's 16 px transparent padding (96 px art). Toolbar sizes
//! use the small mark when the kit has one.
//!
//! Output, under `generated/extension/`: `icon-{16,32,48,128}.png`, `action-{16,24,32}.png` (the mark in the brand
//! colour) and `action-off-{16,24,32}.png` (grey); `wxt/icon/` with the same files in WXT's `public/icon/` layout;
//! and `extension-icons.json`, the `icons` and `action.default_icon` blocks to merge into `manifest.json`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;

use crate::colour::{ContrastRow, Rgb, ratio, threshold};
use crate::model::{Brand, Form, PairKind, PairLevel, Profile, Theme};
use crate::svgtools::{SvgError, inner_and_box, normalise_hex, recolour, to_mono, used_colours};
use crate::text::short_number;

pub const EXT_DIR: &str = "generated/extension";
pub const FRAGMENT_FILE: &str = "generated/extension/extension-icons.json";
pub const ICON_SIZES: [u32; 4] = [16, 32, 48, 128];
pub const ACTION_SIZES: [u32; 3] = [16, 24, 32];
pub const STORE_SIZE: u32 = 128;
/// Chrome Web Store: 96 px art inside 16 px of transparent padding.
pub const STORE_PADDING: u32 = 16;
/// Corner radius as a fraction of the plate side.
pub const PLATE_RADIUS: f64 = 0.22;
/// The mark's share of the plate side.
pub const MARK_SCALE: f64 = 0.78;
/// The grey "inactive" action: 3.9:1 on a white plate; the plate carries the dark toolbar.
pub const OFF_COLOUR: &str = "#808080";
/// The action icon's colour when the kit has this role.
pub const BRAND_ROLE: &str = "primary";
/// Assumed toolbar backgrounds: Chrome's light toolbar and the lightest common dark one (Chrome, Firefox, Edge).
pub const TOOLBARS: [(Theme, &str); 2] = [(Theme::Light, "#FFFFFF"), (Theme::Dark, "#3C3C3C")];
/// Sizes up to this use the small mark when there is one.
pub const SMALL_LIMIT: u32 = 32;

/// What stops the icons from being drawn.
#[derive(Debug)]
pub enum ExtensionError {
    /// A master is not a usable SVG.
    Svg(SvgError),
    /// `icons.background_role` names no role, or a master is missing from the map.
    Missing(String),
}

impl fmt::Display for ExtensionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Svg(error) => write!(f, "{error}"),
            Self::Missing(what) => write!(f, "no such {what}"),
        }
    }
}

impl std::error::Error for ExtensionError {}

impl From<SvgError> for ExtensionError {
    fn from(error: SvgError) -> Self {
        Self::Svg(error)
    }
}

/// One extension PNG: where it goes (relative to the kit), the SVG to render and its side in px.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconJob {
    pub path: String,
    pub svg: String,
    pub size: u32,
}

/// Asset ids of the large and the small source mark, or `None` when the kit has no mark, or only a generated one
/// (`mark:`) in a kit that is no web app: a command-line tool or a library ships no browser extension.
fn sources(brand: &Brand) -> Option<(&str, &str)> {
    if !brand.made.is_empty() && brand.profile != Profile::Web {
        return None;
    }
    let first = |form| {
        brand
            .assets
            .iter()
            .find(|asset| asset.form == form)
            .map(|asset| asset.id.as_str())
    };
    let mark = first(Form::Mark)?;
    Some((mark, first(Form::SmallMark).unwrap_or(mark)))
}

fn plate_colour(brand: &Brand) -> Result<String, ExtensionError> {
    brand
        .roles
        .get(&brand.icons.background_role)
        .map(|role| role.light.to_uppercase())
        .ok_or_else(|| ExtensionError::Missing(format!("role {}", brand.icons.background_role)))
}

/// The brand colour of the action icon: the `primary` role, else the master's first colour.
#[must_use]
pub fn action_colour(brand: &Brand, master: &str) -> String {
    if let Some(role) = brand.roles.get(BRAND_ROLE) {
        return normalise_hex(&role.light);
    }
    used_colours(&recolour(master, &BTreeMap::new()))
        .into_iter()
        .next()
        .unwrap_or_else(|| OFF_COLOUR.to_owned())
}

/// The master centred on a rounded plate; the store size keeps its transparent padding.
///
/// # Errors
///
/// The master is not a usable SVG.
pub fn on_plate(text: &str, plate: &str, size: u32) -> Result<String, SvgError> {
    let (inner, view_box) = inner_and_box(text)?;
    let pad = if size >= STORE_SIZE { STORE_PADDING } else { 0 };
    let plate_side = size - 2 * pad;
    let art = f64::from(plate_side) * MARK_SCALE;
    let offset = (f64::from(size) - art) / 2.0;
    let radius = f64::from(plate_side) * PLATE_RADIUS;
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {size} {size}\" width=\"{size}\" height=\"{size}\">\
         <rect x=\"{pad}\" y=\"{pad}\" width=\"{plate_side}\" height=\"{plate_side}\" rx=\"{}\" fill=\"{plate}\"/>\
         <svg x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" viewBox=\"{view_box}\">{inner}</svg></svg>",
        short_number(radius),
        short_number(offset),
        short_number(offset),
        short_number(art),
        short_number(art),
    ))
}

/// Every painted colour of the master becomes `colour`.
fn solid(text: &str, colour: &str) -> String {
    to_mono(text).replace("currentColor", colour)
}

/// WXT's `public/icon/` name of an output file: `icon-16.png` is `16.png`, action files keep their name.
#[must_use]
pub fn wxt_name(name: &str) -> &str {
    name.strip_prefix("icon-").unwrap_or(name)
}

/// Every extension PNG, flat and in the WXT layout; empty when the kit has no mark.
///
/// # Errors
///
/// A master is not a usable SVG, or `icons.background_role` names no role.
pub fn jobs(
    brand: &Brand,
    masters: &BTreeMap<String, String>,
) -> Result<Vec<IconJob>, ExtensionError> {
    let Some((large_id, small_id)) = sources(brand) else {
        return Ok(Vec::new());
    };
    let master = |id: &str| {
        masters
            .get(id)
            .ok_or_else(|| ExtensionError::Missing(format!("master {id}")))
    };
    let (large, small) = (master(large_id)?, master(small_id)?);
    let plate = plate_colour(brand)?;
    let brand_colour = action_colour(brand, small);
    let none = BTreeMap::new();
    let mut files: Vec<(String, String, u32)> = Vec::new();
    for size in ICON_SIZES {
        let source = if size <= SMALL_LIMIT { small } else { large };
        files.push((format!("icon-{size}.png"), recolour(source, &none), size));
    }
    for size in ACTION_SIZES {
        files.push((
            format!("action-{size}.png"),
            solid(small, &brand_colour),
            size,
        ));
    }
    for size in ACTION_SIZES {
        files.push((
            format!("action-off-{size}.png"),
            solid(small, OFF_COLOUR),
            size,
        ));
    }
    let mut files_on_plate = Vec::with_capacity(files.len());
    for (name, svg, size) in files {
        files_on_plate.push((name, on_plate(&svg, &plate, size)?, size));
    }
    let mut out: Vec<IconJob> = files_on_plate
        .iter()
        .map(|(name, svg, size)| IconJob {
            path: format!("{EXT_DIR}/{name}"),
            svg: svg.clone(),
            size: *size,
        })
        .collect();
    out.extend(files_on_plate.iter().map(|(name, svg, size)| IconJob {
        path: format!("{EXT_DIR}/wxt/icon/{}", wxt_name(name)),
        svg: svg.clone(),
        size: *size,
    }));
    Ok(out)
}

/// The MV3 `icons` and `action` blocks (paths in WXT's `icon/` folder); `None` when the kit has no mark.
#[must_use]
pub fn fragment(brand: &Brand) -> Option<String> {
    sources(brand)?;
    let icons: serde_json::Map<String, serde_json::Value> = ICON_SIZES
        .iter()
        .map(|size| (size.to_string(), format!("icon/{size}.png").into()))
        .collect();
    let default_icon: serde_json::Map<String, serde_json::Value> = ACTION_SIZES
        .iter()
        .map(|size| (size.to_string(), format!("icon/action-{size}.png").into()))
        .collect();
    let document = serde_json::json!({"icons": icons, "action": {"default_icon": default_icon}});
    serde_json::to_string_pretty(&document)
        .ok()
        .map(|text| text + "\n")
}

/// The colour that stands out most against `background`, with its contrast ratio: the first of the sorted colours
/// with the highest one, as Python's `max`.
pub(crate) fn best_colour(colours: &BTreeSet<String>, background: Rgb) -> Option<(&String, f64)> {
    let mut best: Option<(&String, f64)> = None;
    for colour in colours {
        let Some(rgb) = Rgb::parse(colour) else {
            continue;
        };
        let value = ratio(rgb, background);
        if best.is_none_or(|(_, top)| value > top) {
            best = Some((colour, value));
        }
    }
    best
}

/// Contrast of the 16 px icon and action icon on the light and dark toolbars.
///
/// A toolbar icon is a UI component (WCAG 1.4.11, 3:1): it passes when at least one of its colours (the plate or the
/// mark) reaches 3:1 against the toolbar. Empty when the kit has no mark or the small master is unreadable.
#[must_use]
pub fn toolbar_rows(kit: &Path, brand: &Brand) -> Vec<ContrastRow> {
    let Some((_, small_id)) = sources(brand) else {
        return Vec::new();
    };
    let Some(asset) = brand.assets.iter().find(|asset| asset.id == small_id) else {
        return Vec::new();
    };
    let Ok(master) = crate::build::asset_text(kit, brand, asset) else {
        return Vec::new();
    };
    let small = recolour(&master, &BTreeMap::new());
    let Ok(plate) = plate_colour(brand) else {
        return Vec::new();
    };
    let mut icon_colours: BTreeSet<String> = used_colours(&small);
    icon_colours.insert(plate.clone());
    let action_colours = BTreeSet::from([plate, action_colour(brand, &small)]);
    let icons = [
        ("extension icon-16", icon_colours),
        ("extension action-16", action_colours),
    ];
    let required = threshold(PairKind::Ui, PairLevel::Aa);
    let mut rows = Vec::new();
    for (name, colours) in &icons {
        for (theme, toolbar) in TOOLBARS {
            let Some(background) = Rgb::parse(toolbar) else {
                continue;
            };
            let Some((colour, value)) = best_colour(colours, background) else {
                continue;
            };
            let theme_name = match theme {
                Theme::Light => "light",
                Theme::Dark => "dark",
            };
            rows.push(ContrastRow {
                theme,
                fg: (*name).to_owned(),
                bg: format!("{theme_name} toolbar"),
                fg_hex: colour.to_uppercase(),
                bg_hex: toolbar.to_owned(),
                kind: PairKind::Ui,
                level: PairLevel::Aa,
                ratio: value,
                required,
                passes_declared: value >= required,
                passes_aa: value >= required,
                passes_aaa: value >= threshold(PairKind::Ui, PairLevel::Aaa),
                use_: "Browser extension toolbar icon (best of plate and mark colours)".to_owned(),
            });
        }
    }
    rows
}
