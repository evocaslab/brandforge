//! DESIGN.md (Google Labs, spec version `alpha`): `generated/DESIGN.md`, the design system file coding agents read.
//!
//! Port of `src/brandforge/exporters/design_md.py`, which documents the mapping.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use indexmap::IndexMap;
use regex::Regex;
use serde_json::{Map, Value, json};

use super::Files;
use super::brand_yml::normalise_hex;
use crate::model::{
    Brand, Font, FontStyle, Localized, Pair, PairKind, PairLevel, Theme, TokenValue, Voice, Weight,
};
use crate::pyyaml::safe_dump;
use crate::text::{py_float, short_number};
use crate::tokens::{HEADER, font_stack};

const SPEC_VERSION: &str = "alpha";
const OUTPUT: &str = "generated/DESIGN.md";
const FORMAT_VERSION: &str = "alpha";

const ROUNDED_GROUPS: [&str; 3] = ["rounded", "radius", "radii"];
const SPACING_GROUPS: [&str; 2] = ["spacing", "space"];
const MOTION_GROUPS: [&str; 3] = ["motion", "duration", "durations"];

// `$` in Python also matches before a final newline.
static DIMENSION: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^-?\d+(?:\.\d+)?(?:px|em|rem)\n?$").ok());
static DURATION: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^(\d+(?:\.\d+)?)(ms|s)\n?$").ok());

/// The text of the default language.
fn local<'a>(brand: &Brand, text: &'a Localized) -> &'a str {
    text.get(&brand.default_language).map_or("", String::as_str)
}

fn mode_agnostic(brand: &Brand, role: &str) -> bool {
    brand
        .roles
        .get(role)
        .is_some_and(|role| normalise_hex(&role.light) == normalise_hex(&role.dark))
}

fn colours(brand: &Brand) -> Map<String, Value> {
    let mut flat = Map::new();
    let (mut light, mut dark) = (Map::new(), Map::new());
    for (name, role) in &brand.roles {
        let (in_light, in_dark) = (normalise_hex(&role.light), normalise_hex(&role.dark));
        if in_light == in_dark {
            flat.insert(name.clone(), json!(in_light));
        } else {
            light.insert(name.clone(), json!(in_light));
            dark.insert(name.clone(), json!(in_dark));
        }
    }
    for (mode, values) in [("light", light), ("dark", dark)] {
        if !values.is_empty() {
            flat.insert(mode.to_owned(), Value::Object(values));
        }
    }
    flat
}

fn numeric_weights(font: &Font) -> BTreeSet<u32> {
    font.files
        .iter()
        .filter_map(|file| match &file.weight {
            Weight::Number(number) => Some(u32::from(*number)),
            Weight::Text(text) => text.parse().ok(),
        })
        .collect()
}

fn typography(brand: &Brand) -> Map<String, Value> {
    let mut out = Map::new();
    for (name, font) in &brand.fonts {
        out.insert(name.clone(), json!({"fontFamily": font.family}));
        for weight in numeric_weights(font) {
            out.insert(
                format!("{name}-{weight}"),
                json!({"fontFamily": font.family, "fontWeight": weight}),
            );
        }
    }
    out
}

/// The entries of the first `tokens:` group with one of `names`.
fn group<'a>(
    brand: &'a Brand,
    names: &[&str],
) -> impl Iterator<Item = (&'a String, &'a TokenValue)> {
    names
        .iter()
        .find_map(|name| brand.tokens.get(*name))
        .into_iter()
        .flat_map(|group| &group.0)
}

/// The dimensions the spec can type; plain numbers only when `numbers`.
fn dimensions<'a>(
    brand: &'a Brand,
    names: &[&str],
    numbers: bool,
) -> IndexMap<&'a str, &'a TokenValue> {
    group(brand, names)
        .filter(|(_, value)| match value {
            TokenValue::Text(text) => DIMENSION.as_ref().is_some_and(|r| r.is_match(text)),
            TokenValue::Int(_) | TokenValue::Float(_) => numbers,
        })
        .map(|(key, value)| (key.as_str(), value))
        .collect()
}

fn milliseconds(value: &str) -> Option<String> {
    let found = DURATION.as_ref()?.captures(value)?;
    let scale = if &found[2] == "s" { 1000.0 } else { 1.0 };
    let number = found[1].parse::<f64>().ok()? * scale;
    Some(if number.fract() == 0.0 {
        format!("{number:.0}ms")
    } else {
        format!("{}ms", short_number(number))
    })
}

fn motion(brand: &Brand) -> IndexMap<&str, String> {
    group(brand, &MOTION_GROUPS)
        .filter_map(|(key, value)| match value {
            TokenValue::Text(text) => Some((key.as_str(), milliseconds(text)?)),
            TokenValue::Int(_) | TokenValue::Float(_) => None,
        })
        .collect()
}

/// A token reference to `role` as `colours` places it: top level when mode-agnostic, else in the mode group.
fn colour_ref(brand: &Brand, role: &str, mode: &str) -> String {
    if mode_agnostic(brand, role) {
        format!("{{colors.{role}}}")
    } else {
        format!("{{colors.{mode}.{role}}}")
    }
}

struct Component<'a> {
    pair: usize,
    declared: &'a Pair,
    background: String,
    text: String,
}

/// One component per `pairs:` entry and theme, `<bg>-<fg>` (`-dark` when a role differs by mode), in pair order.
fn component_rows(brand: &Brand) -> IndexMap<String, Component<'_>> {
    let mut out = IndexMap::new();
    for (index, pair) in brand.pairs.iter().enumerate() {
        for (theme, mode) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
            if !pair.themes.contains(&theme) {
                continue;
            }
            let grouped = !(mode_agnostic(brand, &pair.bg) && mode_agnostic(brand, &pair.fg));
            let suffix = if theme == Theme::Dark && grouped {
                "-dark"
            } else {
                ""
            };
            out.entry(format!("{}-{}{suffix}", pair.bg, pair.fg))
                .or_insert_with(|| Component {
                    pair: index,
                    declared: pair,
                    background: colour_ref(brand, &pair.bg, mode),
                    text: colour_ref(brand, &pair.fg, mode),
                });
        }
    }
    out
}

fn component_lines(brand: &Brand) -> Vec<String> {
    let rows = component_rows(brand);
    if rows.is_empty() {
        return Vec::new();
    }
    let mut pairs: IndexMap<usize, (&Pair, Vec<String>)> = IndexMap::new();
    for (name, row) in &rows {
        pairs
            .entry(row.pair)
            .or_insert_with(|| (row.declared, Vec::new()))
            .1
            .push(format!("`{name}`"));
    }
    let mut lines = vec![
        "Each component is a declared foreground-on-background pair; `brandforge check` holds it to the stated \
         WCAG level. The `-dark` variant is the same pair in dark mode."
            .to_owned(),
        String::new(),
    ];
    lines.extend(pairs.values().map(|(pair, names)| {
        let kind = match pair.kind {
            PairKind::Text => "text",
            PairKind::LargeText => "large-text",
            PairKind::Ui => "ui",
        };
        let level = match pair.level {
            PairLevel::Aa => "AA",
            PairLevel::Aaa => "AAA",
        };
        let used = if pair.use_.is_empty() {
            String::new()
        } else {
            format!(" {}.", pair.use_)
        };
        format!(
            "- {}: {} on {} ({kind}, {level}).{used}",
            names.join(", "),
            pair.fg,
            pair.bg
        )
    }));
    lines
}

fn token_value(value: &TokenValue) -> Value {
    match value {
        TokenValue::Int(number) => json!(number),
        TokenValue::Float(number) => json!(number),
        TokenValue::Text(text) => json!(text),
    }
}

fn token_map(values: &IndexMap<&str, &TokenValue>) -> Map<String, Value> {
    values
        .iter()
        .map(|(key, value)| ((*key).to_owned(), token_value(value)))
        .collect()
}

/// The token tree of the front matter in output order; an empty category is left out.
fn front_matter(brand: &Brand) -> Value {
    let motion: Map<String, Value> = motion(brand)
        .into_iter()
        .map(|(key, duration)| (key.to_owned(), json!({"duration": duration})))
        .collect();
    let components: Map<String, Value> = component_rows(brand)
        .into_iter()
        .map(|(name, row)| {
            let refs = json!({"backgroundColor": row.background, "textColor": row.text});
            (name, refs)
        })
        .collect();
    let tree = [
        ("version", json!(FORMAT_VERSION)),
        ("name", json!(local(brand, &brand.name))),
        ("description", json!(local(brand, &brand.tagline))),
        ("colors", Value::Object(colours(brand))),
        ("typography", Value::Object(typography(brand))),
        (
            "rounded",
            Value::Object(token_map(&dimensions(brand, &ROUNDED_GROUPS, false))),
        ),
        (
            "spacing",
            Value::Object(token_map(&dimensions(brand, &SPACING_GROUPS, true))),
        ),
        ("motion", Value::Object(motion)),
        ("components", Value::Object(components)),
    ];
    Value::Object(
        tree.into_iter()
            .filter(|(_, value)| match value {
                Value::String(text) => !text.is_empty(),
                Value::Object(map) => !map.is_empty(),
                _ => true,
            })
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    )
}

fn overview(brand: &Brand) -> Vec<String> {
    let mut lines = vec![
        format!(
            "{}: {}",
            local(brand, &brand.name),
            local(brand, &brand.tagline)
        ),
        String::new(),
        format!("- **Mission:** {}", local(brand, &brand.mission)),
        format!("- **Vision:** {}", local(brand, &brand.vision)),
    ];
    lines.extend(brand.values.iter().flatten().map(|value| {
        let costs = value.costs.as_ref().map_or_else(String::new, |costs| {
            format!(" Costs: {}", local(brand, costs))
        });
        format!(
            "- **{}:** {} {}{costs}",
            local(brand, &value.word),
            local(brand, &value.line),
            local(brand, &value.behaviour)
        )
    }));
    lines
}

fn colour_lines(brand: &Brand) -> Vec<String> {
    let mut lines = vec![
        "Colours are roles, not names. Use the role that matches the purpose; dark mode swaps the value."
            .to_owned(),
        String::new(),
    ];
    for (name, role) in &brand.roles {
        let (light, dark) = (normalise_hex(&role.light), normalise_hex(&role.dark));
        let values = if light == dark {
            light
        } else {
            format!("{light} light, {dark} dark")
        };
        let meaning = role
            .meaning
            .as_ref()
            .map(|text| format!(" {}.", local(brand, text)))
            .unwrap_or_default();
        lines.push(format!("- **{name}** ({values}):{meaning}"));
    }
    lines
}

fn typography_lines(brand: &Brand) -> Vec<String> {
    let mut lines = Vec::new();
    for (name, font) in &brand.fonts {
        let licence = font
            .license
            .as_ref()
            .filter(|id| !id.is_empty())
            .map(|id| format!(", licence {id}"))
            .unwrap_or_default();
        lines.push(format!(
            "- **{name}**: {}{licence}. CSS stack: `{}`.",
            font.family,
            font_stack(font)
        ));
        for file in &font.files {
            let weight = match &file.weight {
                Weight::Number(number) => number.to_string(),
                Weight::Text(text) => text.clone(),
            };
            let style = match file.style {
                FontStyle::Normal => "normal",
                FontStyle::Italic => "italic",
            };
            lines.push(format!(
                "  - File `{}` (weight {weight}, {style}), relative to the brand kit.",
                file.path
            ));
        }
    }
    lines
}

fn token_lines(values: &IndexMap<&str, &TokenValue>) -> Vec<String> {
    values
        .iter()
        .map(|(key, value)| {
            let value = match value {
                TokenValue::Int(number) => number.to_string(),
                TokenValue::Float(number) => py_float(*number),
                TokenValue::Text(text) => text.clone(),
            };
            format!("- `{key}`: {value}")
        })
        .collect()
}

fn motion_lines(values: &IndexMap<&str, String>) -> Vec<String> {
    if values.is_empty() {
        return Vec::new();
    }
    let mut lines = vec![
        "Honor `prefers-reduced-motion`: without motion, show the end state at once.".to_owned(),
        String::new(),
    ];
    lines.extend(
        values
            .iter()
            .map(|(key, duration)| format!("- `{key}`: {duration}")),
    );
    lines
}

fn voice_lines(brand: &Brand, voice: &Voice) -> Vec<String> {
    let mut lines = Vec::new();
    if !voice.personality.is_empty() {
        let traits: Vec<String> = voice
            .personality
            .iter()
            .map(|t| format!("{}, not {}", local(brand, &t.is_), local(brand, &t.not_)))
            .collect();
        lines.push(format!("- **Tone of voice:** {}.", traits.join("; ")));
    }
    if !voice.spellings.is_empty() {
        let quoted: Vec<String> = voice
            .spellings
            .iter()
            .map(|word| format!("\"{word}\""))
            .collect();
        lines.push(format!(
            "- **Terminology:** write product names exactly as {}.",
            quoted.join(", ")
        ));
    }
    for language in &brand.languages {
        let code = &language.code;
        let Some(entries) = voice.banned.get(code).filter(|list| !list.is_empty()) else {
            continue;
        };
        let words: Vec<String> = entries
            .iter()
            .map(|entry| match &entry.r#use {
                Some(replacement) => format!("\"{}\" (use \"{replacement}\")", entry.word),
                None => format!("\"{}\"", entry.word),
            })
            .collect();
        lines.push(format!(
            "- **Banned words ({code}):** {}.",
            words.join("; ")
        ));
    }
    lines
}

fn do_dont_lines(brand: &Brand, voice: &Voice) -> Vec<String> {
    voice
        .do_dont
        .iter()
        .flat_map(|rule| {
            [
                format!("- Do: {}", local(brand, &rule.r#do)),
                format!("- Don't: {}", local(brand, &rule.dont)),
            ]
        })
        .collect()
}

/// The body sections in the spec's order; an empty one is left out.
fn sections(brand: &Brand) -> Vec<(&'static str, Vec<String>)> {
    let mut out = vec![
        ("Overview", overview(brand)),
        ("Colors", colour_lines(brand)),
        ("Typography", typography_lines(brand)),
        (
            "Layout",
            token_lines(&dimensions(brand, &SPACING_GROUPS, true)),
        ),
        (
            "Shapes",
            token_lines(&dimensions(brand, &ROUNDED_GROUPS, false)),
        ),
        ("Motion", motion_lines(&motion(brand))),
    ];
    if let Some(voice) = &brand.voice {
        out.push(("Voice & Content Strategy", voice_lines(brand, voice)));
    }
    out.push(("Components", component_lines(brand)));
    if let Some(voice) = &brand.voice {
        out.push(("Do's and Don'ts", do_dont_lines(brand, voice)));
    }
    out.retain(|(_, lines)| !lines.is_empty());
    out
}

/// The text of `generated/DESIGN.md`.
#[must_use]
pub fn render(brand: &Brand) -> Files {
    let tokens = safe_dump(&front_matter(brand));
    let mut text = format!("---\n# {HEADER} Format: DESIGN.md ({SPEC_VERSION}).\n{tokens}---\n");
    for (heading, lines) in sections(brand) {
        for part in ["\n## ", heading, "\n\n", &lines.join("\n"), "\n"] {
            text.push_str(part);
        }
    }
    Files::from([(OUTPUT, text)])
}
