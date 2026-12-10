//! Terminal palette: each colour role as truecolor, the nearest xterm-256 and the nearest ANSI-16 colour, and the
//! contrast of text roles against an assumed dark and light terminal.
//!
//! Port of `src/brandforge/terminal.py`, which documents the rules.

use serde_json::{Map, Value, json};

use crate::colour::{ContrastRow, Rgb, delta_e, ratio, threshold};
use crate::model::{Brand, PairKind, PairLevel, Role, Theme};

pub const TERMINAL_FILE: &str = "generated/terminal.json";
/// Assumed terminal backgrounds: a common dark one and plain white.
const BACKGROUNDS: [(&str, Theme, Rgb); 2] = [
    ("dark", Theme::Dark, Rgb([0x1E, 0x1E, 0x1E])),
    ("light", Theme::Light, Rgb([0xFF, 0xFF, 0xFF])),
];
const NO_COLOR_RULE: &str = "When the NO_COLOR environment variable is set and not empty, print no colour (no SGR \
                             colour codes at all).";
const CUBE_LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
/// xterm's default ANSI-16 colours; the index is the position.
const ANSI16: [(&str, Rgb); 16] = [
    ("black", Rgb([0x00, 0x00, 0x00])),
    ("red", Rgb([0xCD, 0x00, 0x00])),
    ("green", Rgb([0x00, 0xCD, 0x00])),
    ("yellow", Rgb([0xCD, 0xCD, 0x00])),
    ("blue", Rgb([0x00, 0x00, 0xEE])),
    ("magenta", Rgb([0xCD, 0x00, 0xCD])),
    ("cyan", Rgb([0x00, 0xCD, 0xCD])),
    ("white", Rgb([0xE5, 0xE5, 0xE5])),
    ("bright-black", Rgb([0x7F, 0x7F, 0x7F])),
    ("bright-red", Rgb([0xFF, 0x00, 0x00])),
    ("bright-green", Rgb([0x00, 0xFF, 0x00])),
    ("bright-yellow", Rgb([0xFF, 0xFF, 0x00])),
    ("bright-blue", Rgb([0x5C, 0x5C, 0xFF])),
    ("bright-magenta", Rgb([0xFF, 0x00, 0xFF])),
    ("bright-cyan", Rgb([0x00, 0xFF, 0xFF])),
    ("bright-white", Rgb([0xFF, 0xFF, 0xFF])),
];
/// The first xterm-256 index with a fixed value: the cube, then the grey ramp.
const FIRST_FIXED: u8 = 16;

fn xterm_fixed(index: u8) -> Rgb {
    let cube = usize::from(index.saturating_sub(FIRST_FIXED));
    let level = |at: usize| CUBE_LEVELS.get(at % 6).copied().unwrap_or_default();
    if cube < 216 {
        return Rgb([level(cube / 36), level(cube / 6), level(cube)]);
    }
    let grey = 8 + 10 * index.saturating_sub(232);
    Rgb([grey, grey, grey])
}

/// The smallest CIEDE2000 distance; ties go to the lower index.
fn nearest(colour: Rgb, palette: impl Iterator<Item = (u8, Rgb)>) -> (u8, Rgb) {
    palette
        .map(|(index, other)| (delta_e(colour, other), index, other))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or((0, colour), |(_, index, other)| (index, other))
}

/// Two decimals, rounded as Python's `round` does.
fn rounded(value: f64) -> f64 {
    format!("{value:.2}").parse().unwrap_or(value)
}

/// One role value in every terminal colour depth.
fn entry(colour: Rgb) -> Value {
    let [r, g, b] = colour.0;
    let (x256, x256_colour) = nearest(colour, (FIRST_FIXED..=u8::MAX).map(|i| (i, xterm_fixed(i))));
    let (a16, a16_colour) = nearest(colour, (0..).zip(ANSI16.map(|(_, c)| c)));
    let name = ANSI16.get(usize::from(a16)).map_or("", |(name, _)| name);
    // Foreground SGR: 30-37, bright 90-97.
    let sgr = if a16 < 8 { 30 + a16 } else { 82 + a16 };
    let contrast: Map<String, Value> = BACKGROUNDS
        .iter()
        .map(|&(name, _, bg)| (name.to_owned(), json!(rounded(ratio(colour, bg)))))
        .collect();
    json!({
        "truecolor": {"hex": colour.hex(), "fg": format!("38;2;{r};{g};{b}"), "bg": format!("48;2;{r};{g};{b}")},
        "xterm256": {
            "index": x256,
            "hex": x256_colour.hex(),
            "fg": format!("38;5;{x256}"),
            "bg": format!("48;5;{x256}"),
        },
        "ansi16": {"index": a16, "name": name, "hex": a16_colour.hex(), "fg": sgr.to_string()},
        "contrast": contrast,
    })
}

/// Roles used as `fg` of a `kind: text` pair, in first-use order.
#[must_use]
pub fn text_roles(brand: &Brand) -> Vec<&str> {
    let mut found: Vec<&str> = Vec::new();
    for pair in &brand.pairs {
        if pair.kind == PairKind::Text && !found.contains(&pair.fg.as_str()) {
            found.push(&pair.fg);
        }
    }
    found
}

fn value(role: &Role, theme: Theme) -> Option<Rgb> {
    Rgb::parse(match theme {
        Theme::Light => &role.light,
        Theme::Dark => &role.dark,
    })
}

/// The text of `generated/terminal.json`: fixed key order, no timestamps. A colour that is not `#RRGGBB` has no entry;
/// `parse_brand` refuses such a kit.
#[must_use]
pub fn palette_json(brand: &Brand) -> String {
    let backgrounds: Map<String, Value> = BACKGROUNDS
        .iter()
        .map(|&(name, _, bg)| (name.to_owned(), json!(bg.hex())))
        .collect();
    let roles: Map<String, Value> = brand
        .roles
        .iter()
        .map(|(name, role)| {
            let themes: Map<String, Value> = [("light", Theme::Light), ("dark", Theme::Dark)]
                .into_iter()
                .filter_map(|(key, theme)| Some((key.to_owned(), entry(value(role, theme)?))))
                .collect();
            (name.clone(), Value::Object(themes))
        })
        .collect();
    let document = json!({
        "generator": "brandforge",
        "no_color": {"env": "NO_COLOR", "rule": NO_COLOR_RULE, "url": "https://no-color.org"},
        "sgr": "Wrap text as ESC[<fg>m ... ESC[0m; pick truecolor when COLORTERM is truecolor or 24bit.",
        "distance": "CIEDE2000",
        "backgrounds": backgrounds,
        "text_roles": text_roles(brand),
        "roles": roles,
    });
    format!("{document:#}\n")
}

/// Each text role's theme values on the better of the two terminal backgrounds; `use` shows both ratios. A row fails
/// when the value is under 4.5:1 on both (unreadable in any terminal).
#[must_use]
pub fn terminal_rows(brand: &Brand) -> Vec<ContrastRow> {
    let required = threshold(PairKind::Text, PairLevel::Aa);
    let mut rows = Vec::new();
    for name in text_roles(brand) {
        let Some(role) = brand.roles.get(name) else {
            continue;
        };
        for theme in [Theme::Light, Theme::Dark] {
            let Some(colour) = value(role, theme) else {
                continue;
            };
            // The dark background wins a tie, as the first of Python's `max`.
            let [(dark, _, dark_bg), (light, _, light_bg)] = BACKGROUNDS;
            let (on_dark, on_light) = (ratio(colour, dark_bg), ratio(colour, light_bg));
            let (background, bg, best) = if on_light > on_dark {
                (light, light_bg, on_light)
            } else {
                (dark, dark_bg, on_dark)
            };
            let both = format!(
                "{on_dark:.2}:1 on {dark} {}, {on_light:.2}:1 on {light} {}",
                dark_bg.hex(),
                light_bg.hex()
            );
            rows.push(ContrastRow {
                theme,
                fg: name.to_owned(),
                bg: format!("{background} terminal"),
                fg_hex: colour.hex(),
                bg_hex: bg.hex(),
                kind: PairKind::Text,
                level: PairLevel::Aa,
                ratio: best,
                required,
                passes_declared: best >= required,
                passes_aa: best >= required,
                passes_aaa: best >= threshold(PairKind::Text, PairLevel::Aaa),
                use_: format!("Terminal text ({both})"),
            });
        }
    }
    rows
}
