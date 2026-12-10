//! brand.yml (Posit): `generated/_brand.yml`, the brand file Quarto and Shiny read.
//!
//! Port of `src/brandforge/exporters/brand_yml.py`, which documents the mapping.

use serde_json::{Map, Value, json};

use super::Files;
use crate::assets::{AssetRecord, Request, records, resolve};
use crate::model::{Brand, Font, FontFile, FontStyle, Form, Theme, Weight};
use crate::pyyaml::safe_dump;
use crate::text::relative_to;
use crate::tokens::HEADER;

const SPEC_VERSION: &str = "Quarto 1.6.37 schema";
const OUTPUT: &str = "generated/_brand.yml";
const GENERATED_DIR: &str = "generated";

/// brand.yml logo size, the form asked of the resolver, the display size in px.
const LOGO_SIZES: [(&str, Form, u32); 3] = [
    ("small", Form::SmallMark, 16),
    ("medium", Form::Mark, 64),
    ("large", Form::Lockup, 512),
];
/// brand.yml theme colour to brandforge roles, first found wins.
const THEME_ROLES: [(&str, &[&str]); 10] = [
    ("foreground", &["ink", "text", "foreground"]),
    ("background", &["paper", "background"]),
    ("primary", &["primary"]),
    ("secondary", &["muted", "secondary"]),
    ("tertiary", &["surface-sunken", "surface", "tertiary"]),
    ("success", &["success"]),
    ("info", &["info"]),
    ("warning", &["warning"]),
    ("danger", &["danger", "error"]),
    ("link", &["primary-text", "link"]),
];
/// brand.yml typography slot to brandforge font role keys, first found wins.
const FONT_SLOTS: [(&str, &[&str]); 3] = [
    ("base", &["body", "sans", "text", "base"]),
    ("headings", &["display", "heading", "headings"]),
    ("monospace", &["mono", "code", "monospace"]),
];

/// `normalise_hex`: upper case, three digits doubled.
pub(super) fn normalise_hex(value: &str) -> String {
    let digits = value.trim_start_matches('#').to_uppercase();
    if digits.chars().count() == 3 {
        let doubled: String = digits.chars().flat_map(|c| [c, c]).collect();
        return format!("#{doubled}");
    }
    format!("#{digits}")
}

fn brand_name(brand: &Brand) -> &str {
    brand
        .name
        .get(&brand.default_language)
        .map_or("", String::as_str)
}

fn logo(brand: &Brand) -> Map<String, Value> {
    let items = records(brand);
    let alt = brand_name(brand);
    let mut images = Map::new();
    let mut sizes = Map::new();
    let mut image = |record: &AssetRecord| {
        images.entry(record.id.clone()).or_insert_with(
            || json!({"path": relative_to(&record.path, GENERATED_DIR), "alt": alt}),
        );
        Value::String(record.id.clone())
    };
    for (size, form, px) in LOGO_SIZES {
        let pick = |theme| {
            let request = Request {
                form,
                size: px,
                theme: Some(theme),
                reduced_motion: true,
            };
            resolve(&items, request).map(|(record, _)| record)
        };
        let (Some(light), Some(dark)) = (pick(Theme::Light), pick(Theme::Dark)) else {
            continue;
        };
        let value = if light.id == dark.id {
            image(light)
        } else {
            json!({"light": image(light), "dark": image(dark)})
        };
        sizes.insert(size.to_owned(), value);
    }
    if sizes.is_empty() {
        return sizes;
    }
    let mut out = Map::from_iter([("images".to_owned(), Value::Object(images))]);
    out.extend(sizes);
    out
}

fn colour(brand: &Brand) -> Map<String, Value> {
    let palette: Map<String, Value> = brand
        .roles
        .iter()
        .map(|(name, role)| (name.clone(), Value::String(normalise_hex(&role.light))))
        .collect();
    let mut theme = Map::new();
    for (key, candidates) in THEME_ROLES {
        let Some(role) = candidates
            .iter()
            .find(|name| brand.roles.contains_key(**name))
        else {
            continue;
        };
        // A role named like a theme key gets the value, so no name is both a palette entry and a reference.
        let value = if THEME_ROLES.iter().any(|(other, _)| other == role) {
            palette.get(*role).cloned().unwrap_or_default()
        } else {
            Value::String((*role).to_owned())
        };
        theme.insert(key.to_owned(), value);
    }
    let mut out = Map::from_iter([("palette".to_owned(), Value::Object(palette))]);
    out.extend(theme);
    out
}

/// The file's weight when brand.yml can say it (100..900 in steps of 100); a variable range is left out.
fn weight(file: &FontFile) -> Option<u32> {
    let weight = match &file.weight {
        Weight::Number(number) => u32::from(*number),
        Weight::Text(text) => text.parse().ok()?,
    };
    ((100..=900).contains(&weight) && weight % 100 == 0).then_some(weight)
}

fn font_file(file: &FontFile) -> Value {
    let mut entry = Map::new();
    entry.insert(
        "path".to_owned(),
        json!(relative_to(&file.path, GENERATED_DIR)),
    );
    if let Some(weight) = weight(file) {
        entry.insert("weight".to_owned(), json!(weight));
    }
    let style = match file.style {
        FontStyle::Normal => "normal",
        FontStyle::Italic => "italic",
    };
    entry.insert("style".to_owned(), json!(style));
    Value::Object(entry)
}

fn font_role<'a>(brand: &'a Brand, keys: &[&str]) -> Option<&'a Font> {
    keys.iter().find_map(|key| brand.fonts.get(*key))
}

fn typography(brand: &Brand) -> Map<String, Value> {
    let mut families: indexmap::IndexMap<&str, Vec<Value>> = indexmap::IndexMap::new();
    for font in brand.fonts.values().filter(|font| !font.files.is_empty()) {
        let have = families.entry(&font.family).or_default();
        for entry in font.files.iter().map(font_file) {
            if !have.contains(&entry) {
                have.push(entry);
            }
        }
    }
    let mut out = Map::new();
    if !families.is_empty() {
        let fonts: Vec<Value> = families
            .into_iter()
            .map(|(family, files)| json!({"family": family, "source": "file", "files": files}))
            .collect();
        out.insert("fonts".to_owned(), Value::Array(fonts));
    }
    for (slot, keys) in FONT_SLOTS {
        if let Some(font) = font_role(brand, keys) {
            out.insert(slot.to_owned(), json!({"family": font.family}));
        }
    }
    out
}

/// The brand.yml document in output order; sections with nothing to say are left out.
fn document(brand: &Brand) -> Value {
    let meta = Map::from_iter([("name".to_owned(), json!(brand_name(brand)))]);
    let sections = [
        ("meta", meta),
        ("logo", logo(brand)),
        ("color", colour(brand)),
        ("typography", typography(brand)),
    ];
    Value::Object(
        sections
            .into_iter()
            .filter(|(_, value)| !value.is_empty())
            .map(|(key, value)| (key.to_owned(), Value::Object(value)))
            .collect(),
    )
}

/// The text of `generated/_brand.yml`.
#[must_use]
pub fn render(brand: &Brand) -> Files {
    let body = safe_dump(&document(brand));
    let text = format!("# {HEADER} Format: brand.yml ({SPEC_VERSION}).\n{body}");
    Files::from([(OUTPUT, text)])
}
