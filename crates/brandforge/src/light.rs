//! The light kit: `mark:` in a schema-1 `brand.yaml` asks for a generated mark, so a kit needs no master SVG.
//!
//! Two steps, both while the brand loads. [`expand`] turns the short file (plain texts, one colour) into a full
//! schema-1 document, which is then checked like any other kit. [`draw`] adds the mark, a small mark and a wordmark as assets whose
//! SVG text is in [`Brand::made`]; `build` writes them into `generated/`, and every reader of a master finds them there.
//! The letters are outlines of the Inter semibold subset built into the binary (OFL), so no viewer needs a font.

use std::path::{Component, Path};

use serde::Deserialize;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::banner::{self, Face, html_escape};
use crate::colour::{Rgb, ratio, threshold};
use crate::glyphs::num;
use crate::inherit::{Document, merge};
use crate::model::{Asset, Brand, Form, PairKind, PairLevel, Role};
use crate::motion::Motion;
use crate::scaffold::PINNED_FONT;
use crate::sketch::{Shape, monogram, tile};
use crate::svgtools::{inner_and_box, normalise_hex};

/// The key of `brand.yaml` that asks for a generated mark.
pub const KEY: &str = "mark";
const NO_COLOUR: &str = "mark: give `colour`, or a `primary` role to draw the mark in";
const MARK_ID: &str = "mark";
const SMALL_MARK_ID: &str = "small-mark";
const WORDMARK_ID: &str = "wordmark";
/// Width and cap height of the one letter of the small mark: ten whole pixels high at 16 px.
const SMALL_ROOM: (f64, f64) = (44.0, 40.0);
const WHITE: Rgb = Rgb([255, 255, 255]);
/// The dark brand colour is lightened to this ratio on the dark paper.
const DARK_RATIO: f64 = 7.0;
/// Outlines of a long name are larger than a drawn master; the author cannot make them smaller.
const WORDMARK_BYTES: u64 = 32_768;
const SHAPES: [Shape; 5] = [
    Shape::Rounded,
    Shape::Circle,
    Shape::Hexagon,
    Shape::Leaf,
    Shape::Shield,
];
/// Roles that may colour the letters, best first.
const LETTER_ROLES: [&str; 4] = ["on-primary", "paper", "surface", "ink"];

/// The `mark:` block, its shape already checked by `brand.schema-light.json`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    #[serde(default)]
    pub colour: Option<String>,
    #[serde(default)]
    pub letters: Option<String>,
    #[serde(default)]
    pub shape: Option<Shape>,
    #[serde(default)]
    pub motion: Option<Motion>,
}

/// The code of the notice `check` already words on its own, from the font the banner really uses.
pub const BANNER_GLYPHS: &str = "banner-glyph-missing";
/// The scripts of the font in the binary, for messages.
const FONT_HAS: &str = "it has Western European Latin and Cyrillic";

/// Something `mark:` cannot do for this kit; the kit still builds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub code: &'static str,
    pub message: String,
}

fn set(document: &Document, key: &str) -> bool {
    document.get(key).is_some_and(|value| !value.is_null())
}

/// Fill what a short file leaves out, take `mark:` away and return it.
///
/// # Errors
///
/// The colour is not readable on the paper (the line names one that is), or the brand colour is given twice.
pub fn expand(document: &mut Document) -> Result<Spec, String> {
    let block = document.shift_remove(KEY).unwrap_or_default();
    let spec: Spec = serde_json::from_value(block).map_err(|error| format!("{KEY}: {error}"))?;
    fill_texts(document);
    if !set(document, "assets") {
        document.insert("assets".to_owned(), json!([]));
    }
    if let Some(colour) = &spec.colour {
        colour_roles(document, colour)?;
    } else if !set(document, "roles") {
        return Err(NO_COLOUR.to_owned());
    }
    Ok(spec)
}

/// One language when none is listed, plain texts as texts of the default language, and the tagline where the mission or
/// the vision is not written yet.
fn fill_texts(document: &mut Document) {
    if !set(document, "languages") {
        let code = document
            .get("default_language")
            .and_then(Value::as_str)
            .unwrap_or("en");
        let label: String = code.to_uppercase().chars().take(4).collect();
        let languages = json!([{"code": code, "label": label}]);
        document.insert("languages".to_owned(), languages);
    }
    if !set(document, "default_language")
        && let Some(code) = document
            .get("languages")
            .and_then(|languages| languages.pointer("/0/code"))
            .cloned()
    {
        document.insert("default_language".to_owned(), code);
    }
    let language = document
        .get("default_language")
        .and_then(Value::as_str)
        .unwrap_or("en")
        .to_owned();
    // A family may list several languages; a plain text stands for each of them.
    let mut languages: Vec<String> = document
        .get("languages")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.get("code").and_then(Value::as_str))
        .map(str::to_owned)
        .collect();
    if languages.is_empty() {
        languages.push(language);
    }
    for key in ["name", "tagline", "description", "mission", "vision"] {
        if let Some(value) = document.get_mut(key)
            && value.is_string()
        {
            let text = value.take();
            let texts: Map<String, Value> = languages
                .iter()
                .map(|code| (code.clone(), text.clone()))
                .collect();
            *value = Value::Object(texts);
        }
    }
    for key in ["mission", "vision"] {
        if !set(document, key)
            && let Some(tagline) = document.get("tagline").cloned()
        {
            document.insert(key.to_owned(), tagline);
        }
    }
}

/// The roles and pairs of a kit that names one colour; the kit's own `roles` win over the defaults.
fn colour_roles(document: &mut Document, colour: &str) -> Result<(), String> {
    let own = match document.get("roles") {
        None | Some(Value::Null) => json!({}),
        Some(roles) if roles.is_object() => roles.clone(),
        // The schema words this one.
        Some(_) => return Ok(()),
    };
    if own.get("primary").is_some() {
        return Err(format!(
            "{KEY}.colour: `roles.primary` already sets the brand colour; keep one of the two"
        ));
    }
    let paper = |theme: &str, default: Rgb| {
        own.pointer(&format!("/paper/{theme}"))
            .and_then(Value::as_str)
            .and_then(Rgb::parse)
            .unwrap_or(default)
    };
    let (light, dark) = (paper("light", WHITE), paper("dark", Rgb([13, 17, 23])));
    let brand = Rgb::parse(colour)
        .ok_or_else(|| format!("{KEY}.colour: {colour:?} is not a #RRGGBB colour"))?;
    let required = threshold(PairKind::Text, PairLevel::Aa);
    // Links in this colour on the paper, and white letters on a tile of it.
    let backgrounds = [light, WHITE];
    let found = lowest(brand, &backgrounds);
    if found < required {
        let advice = shifted(brand, &backgrounds, required, -1.0).map_or_else(
            || "choose a darker colour".to_owned(),
            |passes| format!("{} (the same hue, darker) passes", passes.hex()),
        );
        return Err(format!(
            "{KEY}.colour: {} is {found:.2}:1 on the light paper {}; links and the letters of the mark need \
             {required}:1. {advice}",
            brand.hex(),
            light.hex(),
        ));
    }
    let glow = shifted(brand, &[dark], DARK_RATIO, 1.0).unwrap_or(WHITE);
    let defaults = json!({
        "paper": {"light": light.hex(), "dark": dark.hex()},
        "surface": {"light": "#F3F5F7", "dark": "#161B22"},
        "ink": {"light": "#16191D", "dark": "#E8ECF1"},
        "muted": {"light": "#57606A", "dark": "#9DA7B3"},
        "primary": {"light": brand.hex(), "dark": glow.hex()},
        "on-primary": {"light": WHITE.hex(), "dark": dark.hex()},
    });
    document.insert("roles".to_owned(), merge(Some(&defaults), &own));
    if !set(document, "pairs") {
        let pairs = json!([
            {"fg": "ink", "bg": "paper", "level": "aaa", "use": "Body text on the page"},
            {"fg": "ink", "bg": "surface", "use": "Body text on a card"},
            {"fg": "muted", "bg": "paper", "use": "Secondary text on the page"},
            {"fg": "primary", "bg": "paper", "use": "Links on the page"},
            {"fg": "on-primary", "bg": "primary", "use": "Text on the brand colour"},
        ]);
        document.insert("pairs".to_owned(), pairs);
    }
    Ok(())
}

// region colour

fn lowest(colour: Rgb, backgrounds: &[Rgb]) -> f64 {
    backgrounds
        .iter()
        .map(|background| ratio(colour, *background))
        .fold(f64::INFINITY, f64::min)
}

/// The nearest colour of the same hue that reaches `required` on every background, going darker (`direction` -1) or
/// lighter (1) in half-percent steps of HSL lightness.
fn shifted(colour: Rgb, backgrounds: &[Rgb], required: f64, direction: f64) -> Option<Rgb> {
    let [hue, saturation, lightness] = hsl(colour);
    (0..=200_u8)
        .map(|step| lightness + direction * f64::from(step) * 0.005)
        .take_while(|level| (0.0..=1.0).contains(level))
        .map(|level| from_hsl(hue, saturation, level))
        .find(|candidate| lowest(*candidate, backgrounds) >= required)
}

/// Hue in sixths of a turn, saturation and lightness 0 to 1.
fn hsl(colour: Rgb) -> [f64; 3] {
    let [red, green, blue] = colour.0.map(|channel| f64::from(channel) / 255.0);
    let (high, low) = (red.max(green).max(blue), red.min(green).min(blue));
    let (chroma, lightness) = (high - low, f64::midpoint(high, low));
    if chroma <= 0.0 {
        return [0.0, 0.0, lightness];
    }
    let hue = if high <= red {
        ((green - blue) / chroma).rem_euclid(6.0)
    } else if high <= green {
        (blue - red) / chroma + 2.0
    } else {
        (red - green) / chroma + 4.0
    };
    let saturation = chroma / (1.0 - (2.0 * lightness - 1.0).abs());
    [hue, saturation, lightness]
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to 0 to 255"
)]
fn from_hsl(hue: f64, saturation: f64, lightness: f64) -> Rgb {
    let reach = saturation * lightness.min(1.0 - lightness);
    Rgb([0.0, 8.0, 4.0].map(|offset| {
        let at = (offset + hue * 2.0).rem_euclid(12.0);
        let value = lightness - reach * (at - 3.0).min(9.0 - at).clamp(-1.0, 1.0);
        (value * 255.0).round().clamp(0.0, 255.0) as u8
    }))
}

// endregion
// region mark

/// One or two capitals from a name: the first letters of its first and last word, or the first two of a single word.
#[must_use]
pub fn initials(name: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    let mut before = ' ';
    // An accent of its own code point is part of its letter, not the end of a word.
    for ch in name.nfc().filter(|ch| !is_combining_mark(*ch)) {
        if ch.is_alphanumeric() {
            let starts = !before.is_alphanumeric() || (before.is_lowercase() && ch.is_uppercase());
            match words.last_mut() {
                Some(word) if !starts => word.push(ch),
                _ => words.push(ch.to_string()),
            }
        }
        before = ch;
    }
    let letters: String = match words.as_slice() {
        [] => String::new(),
        [word] => word.chars().take(2).collect(),
        [first, .., last] => first.chars().take(1).chain(last.chars().take(1)).collect(),
    };
    letters.to_uppercase()
}

/// The tile of a name: always the same one, spread over the shapes, so two names with the same letters often differ.
#[must_use]
pub fn shape_for(name: &str) -> Shape {
    let first = Sha256::digest(name.as_bytes())
        .first()
        .copied()
        .unwrap_or(0);
    SHAPES
        .into_iter()
        .cycle()
        .nth(usize::from(first))
        .unwrap_or(Shape::Rounded)
}

/// The room for the letters (width, cap height) and their middle, per tile.
const fn letter_box(shape: Shape) -> ((f64, f64), f64) {
    match shape {
        Shape::Rounded | Shape::Square => ((48.0, 32.0), 32.0),
        Shape::Circle | Shape::Leaf => ((46.0, 30.0), 32.0),
        Shape::Hexagon => ((43.0, 29.0), 32.0),
        Shape::Shield => ((44.0, 28.0), 28.0),
    }
}

/// The colours of the mark: the `primary` role and the first role that reads on it in both themes, with its name.
fn mark_roles(brand: &Brand) -> Result<(&Role, &'static str, &Role), String> {
    let primary = brand
        .roles
        .get("primary")
        .ok_or_else(|| NO_COLOUR.to_owned())?;
    let required = threshold(PairKind::Text, PairLevel::Aa);
    let reads = |fg: &str, bg: &str| {
        Rgb::parse(fg)
            .zip(Rgb::parse(bg))
            .is_some_and(|(fg, bg)| ratio(fg, bg) >= required)
    };
    LETTER_ROLES
        .into_iter()
        .filter_map(|name| Some((primary, name, brand.roles.get(name)?)))
        .find(|(_, _, role)| {
            reads(&role.light, &primary.light) && reads(&role.dark, &primary.dark)
        })
        .ok_or_else(|| {
            format!(
                "{KEY}: no role reads at {required}:1 on `primary` in light and dark; add an `on-primary` role that \
                 does"
            )
        })
}

fn asset(id: &str, form: Form, colours: &[&str]) -> Asset {
    Asset {
        id: id.to_owned(),
        form,
        path: format!("generated/{id}.svg"),
        label: None,
        note: None,
        animated: false,
        animation: None,
        dark: true,
        dark_path: None,
        // By name, so another role with the same light value cannot take over the dark one.
        colour_map: colours
            .iter()
            .map(|role| ((*role).to_owned(), (*role).to_owned()))
            .collect(),
        accept_dark_look: true,
        // One colour would hide the letters in the tile.
        mono: Some(false),
        max_bytes: (form == Form::Lockup).then_some(WORDMARK_BYTES),
        safe_radius: None,
    }
}

/// Add the generated mark, small mark and wordmark to a brand; a kit with a `mark` master of its own keeps that one.
///
/// # Errors
///
/// An asset below `generated/`, no role to draw in, or letters the built-in font does not have.
pub fn draw(brand: &mut Brand, spec: &Spec) -> Result<(), String> {
    outside_generated(brand)?;
    // One glyph per letter, however the file spells an accent.
    for text in brand.name.values_mut().chain(brand.tagline.values_mut()) {
        *text = text.nfc().collect();
    }
    brand.built_in_font = true;
    brand.notices = notices(brand, spec)?;
    if own_mark(brand).is_some() {
        return Ok(());
    }
    let (drawn, made) = drawings(brand, spec)?;
    brand.tile = Some(drawn);
    let motion = spec
        .motion
        .unwrap_or_else(|| Motion::default_for(brand.profile));
    brand.motion = (motion != Motion::Still).then_some(motion);
    for (asset, text) in made {
        brand.made.insert(asset.path.clone(), text);
        brand.assets.push(asset);
    }
    Ok(())
}

fn own_mark(brand: &Brand) -> Option<&Asset> {
    brand.assets.iter().find(|asset| asset.form == Form::Mark)
}

/// Whether a path of the kit points into `generated/`, also as `./generated/` or `masters/../generated/`.
fn below_generated(path: &str) -> bool {
    let mut parts: Vec<Component> = Vec::new();
    for part in Path::new(path).components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir if matches!(parts.last(), Some(Component::Normal(_))) => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    // Some file systems do not tell `Generated` from `generated`.
    parts
        .first()
        .is_some_and(|first| first.as_os_str().eq_ignore_ascii_case("generated"))
}

/// The generated mark is the natural start of a drawn one, but `build` removes what it did not make in `generated/`.
fn outside_generated(brand: &Brand) -> Result<(), String> {
    for asset in &brand.assets {
        for path in std::iter::once(&asset.path).chain(&asset.dark_path) {
            if below_generated(path) {
                return Err(format!(
                    "assets.{}: {path} is in the output directory, where `brandforge build` would delete it; copy it \
                     to masters/ first and name that path",
                    asset.id
                ));
            }
        }
    }
    Ok(())
}

fn notices(brand: &Brand, spec: &Spec) -> Result<Vec<Notice>, String> {
    let mut found = Vec::new();
    let own = own_mark(brand);
    if let Some(asset) = own
        && (spec.letters.is_some() || spec.shape.is_some() || spec.motion.is_some())
    {
        found.push(Notice {
            code: "mark-keys-unused",
            message: format!(
                "`letters`, `shape` and `motion` of `{KEY}:` do nothing: the asset {} ({}) is the mark of this kit; \
                 remove them, or the asset",
                asset.id, asset.path
            ),
        });
    }
    let face = Face::from_bytes(PINNED_FONT).map_err(|error| error.0)?;
    let text = |texts: &crate::model::Localized| {
        texts
            .get(&brand.default_language)
            .cloned()
            .unwrap_or_default()
    };
    let name = text(&brand.name);
    let missing = face.missing(&name);
    if own.is_none()
        && !missing.is_empty()
        && brand.assets.iter().all(|asset| asset.form != Form::Lockup)
    {
        found.push(Notice {
            code: "wordmark-glyph-missing",
            message: format!(
                "no wordmark: the built-in font has no glyph for {missing:?} in the name ({FONT_HAS}); add a drawn \
                 `lockup` asset"
            ),
        });
    }
    let missing = face.missing(&(name + &text(&brand.tagline)));
    if !missing.is_empty() && brand.fonts.values().all(|font| font.files.is_empty()) {
        found.push(Notice {
            code: BANNER_GLYPHS,
            message: format!(
                "the built-in font has no glyph for {missing:?} in the name or tagline ({FONT_HAS}): the banner \
                 draws an empty box; add a font file that covers them (`fonts:`)"
            ),
        });
    }
    Ok(found)
}

/// What a generated mark looks like, for comparing marks across kits (`report`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tile {
    pub letters: String,
    pub shape: Shape,
    /// The light brand colour, `#RRGGBB`.
    pub colour: String,
}

/// Marks of one hue within this many degrees look like the same colour.
const NEAR_HUE: f64 = 30.0;
/// Below this saturation a colour reads as grey.
const GREY: f64 = 0.15;

/// Whether two tiles with equal letters and shape would be taken for one another: their colours are near.
#[must_use]
pub fn near_colours(first: &str, second: &str) -> bool {
    let Some((first, second)) = Rgb::parse(first).zip(Rgb::parse(second)) else {
        return false;
    };
    let ([hue, saturation, _], [other_hue, other_saturation, _]) = (hsl(first), hsl(second));
    match (saturation < GREY, other_saturation < GREY) {
        (true, true) => true,
        (false, false) => {
            let apart = (hue - other_hue).abs();
            apart.min(6.0 - apart) * 60.0 < NEAR_HUE
        }
        _ => false,
    }
}

/// The shapes a mark can take, the ones picked from a name first.
#[must_use]
pub fn shapes() -> [Shape; 6] {
    let [rounded, circle, hexagon, leaf, shield] = SHAPES;
    [rounded, circle, hexagon, leaf, shield, Shape::Square]
}

fn drawings(brand: &Brand, spec: &Spec) -> Result<(Tile, Vec<(Asset, String)>), String> {
    let name = brand
        .name
        .get(&brand.default_language)
        .ok_or_else(|| format!("name: no text in {}", brand.default_language))?;
    let (primary, letter_name, letter) = mark_roles(brand)?;
    let letters = spec
        .letters
        .as_ref()
        .map_or_else(|| initials(name), |letters| letters.nfc().collect());
    let face = Face::from_bytes(PINNED_FONT).map_err(|error| error.0)?;
    if letters.trim().is_empty() || !face.missing(&letters).is_empty() {
        return Err(format!(
            "{KEY}.letters: the built-in font cannot draw {letters:?} ({FONT_HAS}); set 1 to 3 letters it has"
        ));
    }
    let shape = spec.shape.unwrap_or_else(|| shape_for(name));
    let (room, middle) = letter_box(shape);
    let fill = format!("fill=\"{}\"", normalise_hex(&primary.light));
    let ink = normalise_hex(&letter.light);
    let label = html_escape(name);
    let on_tile = |letters: &str, room: (f64, f64)| -> Result<String, String> {
        let drawing =
            tile(shape, 0.0, &fill) + &monogram(face.glyphs(), letters, room, middle, &ink)?;
        Ok(format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 64 64\" role=\"img\" aria-label=\"{label}\">\
             <title>{label}</title>{drawing}</svg>\n"
        ))
    };
    let mark = on_tile(&letters, room)?;
    let lacks = |form: Form| brand.assets.iter().all(|asset| asset.form != form);
    // The kit may use `mark`, `small-mark` or `wordmark` for a file of another form.
    let free = |id: &str| {
        let taken = |id: &str| brand.assets.iter().any(|asset| asset.id == id);
        let mut found = id.to_owned();
        let mut count = 1;
        while taken(&found) {
            found = match count {
                1 => format!("drawn-{id}"),
                _ => format!("drawn-{id}-{count}"),
            };
            count += 1;
        }
        found
    };
    let mut made = Vec::new();
    if lacks(Form::SmallMark) {
        // Two letters blur in a 16 px browser tab.
        let first: String = letters.chars().take(1).collect();
        made.push((
            asset(
                &free(SMALL_MARK_ID),
                Form::SmallMark,
                &["primary", letter_name],
            ),
            on_tile(&first, SMALL_ROOM)?,
        ));
    }
    if face.missing(name).is_empty() && lacks(Form::Lockup) {
        let text_role = banner::text_role(brand).unwrap_or("primary");
        let colour = brand.roles.get(text_role).unwrap_or(primary);
        made.push((
            asset(
                &free(WORDMARK_ID),
                Form::Lockup,
                &["primary", letter_name, text_role],
            ),
            wordmark(&face, &mark, name, &normalise_hex(&colour.light))?,
        ));
    }
    made.insert(
        0,
        (
            asset(&free(MARK_ID), Form::Mark, &["primary", letter_name]),
            mark,
        ),
    );
    let drawn = Tile {
        letters,
        shape,
        colour: normalise_hex(&primary.light),
    };
    Ok((drawn, made))
}

/// The mark and the name on one line, 64 units high.
fn wordmark(face: &Face, mark: &str, name: &str, colour: &str) -> Result<String, String> {
    const SIZE: f64 = 40.0;
    const LEFT: f64 = 80.0;
    const BASELINE: f64 = 46.0;
    let (inner, _) = inner_and_box(mark).map_err(|error| error.to_string())?;
    // Without the mark's own title: the root has the same one.
    let drawing = inner
        .split_once("</title>")
        .map_or(inner, |(_, drawing)| drawing);
    let width = (LEFT + face.width(name, SIZE).map_err(|error| error.0)? + 2.0).ceil();
    let path = face
        .path(name, SIZE, LEFT, BASELINE)
        .map_err(|error| error.0)?;
    let label = html_escape(name);
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} 64\" role=\"img\" aria-label=\"{label}\">\
         <title>{label}</title>{drawing}<path fill=\"{colour}\" d=\"{path}\"/></svg>\n",
        num(width)
    ))
}

// endregion

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_come_from_the_first_and_the_last_word() {
        for (name, letters) in [
            ("example-lint", "EL"),
            ("Example Co", "EC"),
            ("ex_lib_parser", "EP"),
            ("exampleTool", "ET"),
            ("example", "EX"),
            ("x", "X"),
            ("--", ""),
            // The accent as a code point of its own, then in one with its letter.
            ("E\u{301}clair", "\u{c9}C"),
            ("\u{c9}clair", "\u{c9}C"),
            ("cafe\u{301}-e\u{301}tude", "C\u{c9}"),
            // No code point has this pair: the letter alone.
            ("x\u{301}ample", "XA"),
        ] {
            assert_eq!(initials(name), letters, "{name}");
        }
    }

    #[test]
    fn a_path_into_the_output_is_seen_through_its_dots() {
        for path in [
            "generated/mark.svg",
            "./generated/mark.svg",
            "masters/../generated/mark.svg",
            "Generated/mark.svg",
        ] {
            assert!(below_generated(path), "{path}");
        }
        for path in [
            "masters/mark.svg",
            "masters/generated/mark.svg",
            "../family/masters/mark.svg",
            "generated-mark.svg",
        ] {
            assert!(!below_generated(path), "{path}");
        }
    }

    #[test]
    fn names_spread_over_every_shape_and_keep_theirs() {
        let mut seen = Vec::new();
        for number in 0..60 {
            let name = format!("example-{number}");
            let shape = shape_for(&name);
            assert_eq!(shape, shape_for(&name));
            if !seen.contains(&shape) {
                seen.push(shape);
            }
        }
        assert_eq!(seen.len(), SHAPES.len());
    }

    #[test]
    fn hsl_goes_there_and_back() {
        for hex in [
            "#0B7285", "#FACC15", "#7C3AED", "#000000", "#FFFFFF", "#808080", "#DC2626",
        ] {
            let back = Rgb::parse(hex).map(|rgb| {
                let [hue, saturation, lightness] = hsl(rgb);
                from_hsl(hue, saturation, lightness).hex()
            });
            assert_eq!(back.as_deref(), Some(hex));
        }
    }
}
