//! README banner (light and dark SVG), the `readme-header.md` snippet and the social preview cards.
//!
//! Port of `src/brandforge/banner.py`; `tests/parity_banner.rs` compares it with vectors the Python reference
//! computes. The text is drawn as SVG paths from the kit's own font file (no `<text>`): the font is the first `fonts`
//! family (`sans` first, then declaration order) with a `files` entry that exists in the kit, of its files the one
//! whose weight is closest to 600. Advances come from `hmtx`, pair kerning from the font's GPOS `kern` feature;
//! there is no other shaping. Without a usable font file the banner and cards show the mark only.
//!
//! The glyph work is in [`crate::glyphs`]; its module docs list the outlines Python draws and this port refuses
//! (such a face does not load, so the kit reads as "no usable font file", as for a corrupt file).
//!
//! The text colour is the role `ink` when the kit has it, else the `fg` of the first `text` pair (else the first
//! role): its light value on the light banner and the cards, its dark value on the dark banner.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::colour::{ContrastRow, Rgb, ratio, threshold};
use crate::fonts::locate;
use crate::glyphs::{FontError, Glyphs, num};
use crate::model::{Brand, Font, FontFile, PairKind, PairLevel, Theme, Weight};
use crate::scaffold::PINNED_FONT;
use crate::svgtools::{SvgError, inner_and_box, normalise_hex};

const KIT_DIR: &str = "brand";
const GENERATED_DIR: &str = "generated";
pub const BANNER_FILE: &str = "generated/banner.svg";
pub const BANNER_DARK_FILE: &str = "generated/banner-dark.svg";
pub const HEADER_FILE: &str = "generated/readme-header.md";
/// Open Graph's 1.91:1 card and GitHub's social preview.
pub const SOCIAL_SIZES: [(u32, u32); 2] = [(1200, 630), (1280, 640)];
pub const TEXT_ROLE: &str = "ink";
pub const TARGET_WEIGHT: i64 = 600;
/// GitHub's page backgrounds behind a README: light, and the default dark theme.
pub const GITHUB: [(Theme, &str); 2] = [(Theme::Light, "#FFFFFF"), (Theme::Dark, "#0D1117")];

// Banner geometry in px (the SVG's own size): the mark is a square at left, the text block to its right.
const HEIGHT: f64 = 120.0;
const MARK: f64 = 96.0;
const MARK_Y: f64 = 12.0;
const GAP: f64 = 24.0;
const NAME_SIZE: f64 = 48.0;
const NAME_BASELINE: f64 = 58.0;
const TAG_SIZE: f64 = 22.0;
const TAG_BASELINE: f64 = 93.0;
/// Room for a last glyph that overhangs its advance.
const PAD_RIGHT: f64 = 4.0;

// Social card geometry, as fractions of the card height; text never comes closer to the sides than `CARD_SIDE`.
const CARD_MARK: f64 = 0.34;
const CARD_NAME: f64 = 0.12;
const CARD_TAG: f64 = 0.055;
const CARD_SIDE: u32 = 80;
const NO_FONT_MARK: f64 = 0.5;

/// What stops a banner or card from being built.
#[derive(Debug)]
pub enum BannerError {
    /// The mark is not a usable SVG.
    Svg(SvgError),
    /// A table of the font cannot be read, or an outline is one this port does not draw.
    Font(FontError),
    /// The brand has no name or tagline in its default language.
    NoText(String),
    /// The brand has no roles (the schema forbids it).
    NoRoles,
}

impl fmt::Display for BannerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Svg(error) => write!(f, "{error}"),
            Self::Font(error) => write!(f, "{error}"),
            Self::NoText(language) => write!(f, "no name or tagline in {language}"),
            Self::NoRoles => write!(f, "the brand has no roles"),
        }
    }
}

impl std::error::Error for BannerError {}

impl From<SvgError> for BannerError {
    fn from(error: SvgError) -> Self {
        Self::Svg(error)
    }
}

impl From<FontError> for BannerError {
    fn from(error: FontError) -> Self {
        Self::Font(error)
    }
}

/// `html.escape`: `&`, `<`, `>`, `"` and `'`.
pub(crate) fn html_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}

/// Python's `str.isspace`: `char::is_whitespace` plus the four separators `\x1c`..`\x1f`.
pub(crate) fn is_space(ch: char) -> bool {
    ch.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&ch)
}

/// The greatest whole number not above `value`, within `0..=i32::MAX` (a search, so no lossy cast).
fn whole(value: f64) -> i32 {
    let (mut low, mut high) = (0_i32, i32::MAX);
    while low < high {
        let mid = low + (high - low) / 2 + 1;
        if f64::from(mid) <= value {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    low
}

// region font

/// How far the file's weight (or weight range of a variable font) is from `target`. A weight text that is not
/// numbers (the schema refuses it) is as far as it gets, so it sorts last.
#[must_use]
pub fn weight_distance(file: &FontFile, target: i64) -> i64 {
    match &file.weight {
        Weight::Number(number) => (i64::from(*number) - target).abs(),
        Weight::Text(text) => {
            let (low, high) = text.split_once(' ').unwrap_or((text, ""));
            let high = if high.is_empty() { low } else { high };
            match (low.trim().parse::<i64>(), high.trim().parse::<i64>()) {
                (Ok(lo), Ok(hi)) if lo <= target && target <= hi => 0,
                (Ok(lo), Ok(hi)) => (lo - target).abs().min((hi - target).abs()),
                _ => i64::MAX,
            }
        }
    }
}

/// The families in the order the banner tries them: `sans` first, then declaration order.
fn families(brand: &Brand) -> Vec<&Font> {
    let mut names: Vec<&String> = brand.fonts.keys().collect();
    names.sort_by_key(|name| name.as_str() != "sans");
    names
        .into_iter()
        .filter_map(|name| brand.fonts.get(name))
        .collect()
}

/// The existing files of the first family that has one, nearest to `weight` first.
#[must_use]
pub fn font_files(kit: &Path, brand: &Brand, weight: i64) -> Vec<PathBuf> {
    for font in families(brand) {
        let mut found: Vec<(PathBuf, &FontFile)> = font
            .files
            .iter()
            .filter_map(|file| {
                let path = locate(kit, &file.path, &brand.family_dirs)?;
                path.is_file().then_some((path, file))
            })
            .collect();
        if !found.is_empty() {
            found.sort_by_key(|(_, file)| weight_distance(file, weight));
            return found.into_iter().map(|(path, _)| path).collect();
        }
    }
    Vec::new()
}

/// The banner's font file; `None` when no declared file exists in the kit.
#[must_use]
pub fn font_file(kit: &Path, brand: &Brand) -> Option<PathBuf> {
    font_files(kit, brand, TARGET_WEIGHT).into_iter().next()
}

/// One font file, ready to turn a string into an SVG path.
pub struct Face {
    glyphs: Glyphs,
}

impl Face {
    /// Read a font file.
    ///
    /// # Errors
    ///
    /// The file cannot be read, is not a font this port can draw, or lacks a table (`hmtx`, `head`, `OS/2`, `glyf`).
    pub fn open(path: &Path) -> Result<Self, FontError> {
        let bytes = fs::read(path)
            .map_err(|error| FontError(format!("cannot read {}: {error}", path.display())))?;
        Self::from_bytes(&bytes)
    }

    /// Read a font from memory.
    ///
    /// # Errors
    ///
    /// As [`Face::open`], without the file.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, FontError> {
        Ok(Self {
            glyphs: Glyphs::from_bytes(bytes)?,
        })
    }

    pub(crate) const fn glyphs(&self) -> &Glyphs {
        &self.glyphs
    }

    #[must_use]
    pub fn upm(&self) -> u16 {
        self.glyphs.upm()
    }

    /// The `OS/2` cap height in font units (`0.7 * upm`, truncated, when the font has none).
    #[must_use]
    pub fn cap_height(&self) -> f64 {
        self.glyphs.cap_height()
    }

    #[must_use]
    pub fn has(&self, ch: char) -> bool {
        self.glyphs.has(ch)
    }

    /// The characters of `text` the font has no glyph for, each once, in order (spaces are never missing).
    #[must_use]
    pub fn missing(&self, text: &str) -> String {
        let mut out = String::new();
        for ch in text.chars() {
            if !is_space(ch) && !self.has(ch) && !out.contains(ch) {
                out.push(ch);
            }
        }
        out
    }

    /// The width of `text` at `size` px.
    ///
    /// # Errors
    ///
    /// A table cannot be read.
    pub fn width(&self, text: &str, size: f64) -> Result<f64, FontError> {
        self.glyphs.width(text, size)
    }

    /// The outline of `text` at `size` px, its origin at (`x`, `baseline`), as path data.
    ///
    /// # Errors
    ///
    /// A table cannot be read, or an outline is one this port does not draw.
    pub fn path(&self, text: &str, size: f64, x: f64, baseline: f64) -> Result<String, FontError> {
        self.glyphs.path(text, size, x, baseline)
    }
}

/// The font in the binary, for a kit with `mark:` and no font file of its own.
fn built_in(brand: &Brand) -> Option<Face> {
    brand
        .built_in_font
        .then(|| Face::from_bytes(PINNED_FONT).ok())
        .flatten()
}

/// The banner's font, or `None` when there is no usable file (missing or unreadable) and no `mark:`.
#[must_use]
pub fn load_face(kit: &Path, brand: &Brand) -> Option<Face> {
    banner_faces(kit, brand).into_iter().next()
}

/// The faces the banner and the cards draw with: every readable subset, nearest to the banner's weight first, or the
/// built-in font of a `mark:` kit without a font file. Empty when there is no usable font, which includes a kit whose
/// nearest file cannot be read.
#[must_use]
pub fn banner_faces(kit: &Path, brand: &Brand) -> Vec<Face> {
    match font_file(kit, brand) {
        Some(path) if Face::open(&path).is_ok() => load_faces(kit, brand, TARGET_WEIGHT),
        Some(_) => Vec::new(),
        None => built_in(brand).into_iter().collect(),
    }
}

/// `text` cut into runs, each with the first face that has its characters.
fn runs<'a>(faces: &'a [Face], text: &str) -> Vec<(&'a Face, String)> {
    // One face draws the whole text, so that kerning is not lost at a character it lacks.
    if let [face] = faces {
        return vec![(face, text.to_owned())];
    }
    let mut out: Vec<(&Face, String)> = Vec::new();
    for ch in text.chars() {
        if let Some((face, run)) = out.last_mut()
            && face.has(ch)
        {
            run.push(ch);
        } else {
            let face = faces.iter().find(|face| face.has(ch)).or(faces.first());
            if let Some(face) = face {
                out.push((face, ch.to_string()));
            }
        }
    }
    out
}

/// The width of `text` at `size` px, drawn with `faces`.
pub(crate) fn faces_width(faces: &[Face], text: &str, size: f64) -> Result<f64, FontError> {
    let mut total = 0.0;
    for (face, run) in runs(faces, text) {
        total += face.width(&run, size)?;
    }
    Ok(total)
}

/// The path data of `text` from `x`, drawn with `faces`.
pub(crate) fn faces_path(
    faces: &[Face],
    text: &str,
    size: f64,
    x: f64,
    baseline: f64,
) -> Result<String, FontError> {
    let mut cursor = x;
    let mut data = String::new();
    for (face, run) in runs(faces, text) {
        data.push_str(&face.path(&run, size, cursor, baseline)?);
        cursor += face.width(&run, size)?;
    }
    Ok(data)
}

/// Every readable file of [`font_files`]: split subsets (Latin, Cyrillic) complete each other.
#[must_use]
pub fn load_faces(kit: &Path, brand: &Brand, weight: i64) -> Vec<Face> {
    font_files(kit, brand, weight)
        .iter()
        .filter_map(|path| Face::open(path).ok())
        .collect()
}

// endregion
// region colours

/// The role the banner text is painted in: `ink`, else the first `text` pair's fg, else the first role.
#[must_use]
pub fn text_role(brand: &Brand) -> Option<&str> {
    if brand.roles.contains_key(TEXT_ROLE) {
        return Some(TEXT_ROLE);
    }
    brand
        .pairs
        .iter()
        .find(|pair| pair.kind == PairKind::Text && brand.roles.contains_key(&pair.fg))
        .map(|pair| pair.fg.as_str())
        .or_else(|| brand.roles.keys().next().map(String::as_str))
}

/// The text colour in a theme, `#RRGGBB` in capitals.
#[must_use]
pub fn text_colour(brand: &Brand, theme: Theme) -> Option<String> {
    let role = brand.roles.get(text_role(brand)?)?;
    let value = match theme {
        Theme::Light => &role.light,
        Theme::Dark => &role.dark,
    };
    Some(normalise_hex(value).to_uppercase())
}

// endregion
// region output

/// A social card: where it goes (relative to the kit), its SVG and its size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub path: String,
    pub svg: String,
    pub width: u32,
    pub height: u32,
}

/// Every banner output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Banners {
    /// Relative path and content, in write order.
    pub texts: Vec<(String, String)>,
    pub cards: Vec<Card>,
}

fn nested(mark: &str, x: f64, y: f64, side: f64) -> Result<String, SvgError> {
    let (inner, view_box) = inner_and_box(mark)?;
    Ok(format!(
        "<svg x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" viewBox=\"{view_box}\">{inner}</svg>",
        num(x),
        num(y),
        num(side),
        num(side)
    ))
}

fn open(width: f64, height: f64, name: &str) -> String {
    let label = html_escape(name);
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\" role=\"img\" \
         aria-label=\"{label}\"><title>{label}</title>",
        w = num(width),
        h = num(height)
    )
}

fn text_path(
    faces: &[Face],
    text: &str,
    size: f64,
    x: f64,
    baseline: f64,
    colour: &str,
) -> Result<String, FontError> {
    if text.is_empty() {
        return Ok(String::new());
    }
    Ok(format!(
        "<path fill=\"{colour}\" d=\"{}\"/>",
        faces_path(faces, text, size, x, baseline)?
    ))
}

/// One banner and its width in px.
///
/// # Errors
///
/// The mark is not a usable SVG, or the font cannot draw the text.
pub fn banner_svg(
    mark: Option<&str>,
    faces: &[Face],
    name: &str,
    tagline: &str,
    colour: &str,
) -> Result<(String, i32), BannerError> {
    let mut parts = String::new();
    let mut x = 0.0;
    if let Some(mark) = mark {
        parts.push_str(&nested(mark, 0.0, MARK_Y, MARK)?);
        x = MARK + GAP;
    }
    let mut width = if mark.is_some() { MARK } else { 0.0 };
    if !faces.is_empty() {
        parts.push_str(&text_path(
            faces,
            name,
            NAME_SIZE,
            x,
            NAME_BASELINE,
            colour,
        )?);
        parts.push_str(&text_path(
            faces,
            tagline,
            TAG_SIZE,
            x,
            TAG_BASELINE,
            colour,
        )?);
        width = x
            + faces_width(faces, name, NAME_SIZE)?.max(faces_width(faces, tagline, TAG_SIZE)?)
            + PAD_RIGHT;
    }
    let pixels = whole(width.round_ties_even()).max(1);
    Ok((
        format!("{}{parts}</svg>\n", open(f64::from(pixels), HEIGHT, name)),
        pixels,
    ))
}

/// An opaque social card: the mark centred above the name and the tagline.
///
/// # Errors
///
/// As [`banner_svg`].
pub fn card_svg(
    mark: Option<&str>,
    faces: &[Face],
    name: &str,
    tagline: &str,
    size: (u32, u32),
    background: &str,
    colour: &str,
) -> Result<String, BannerError> {
    let (width, height) = size;
    let mut parts = format!("<rect width=\"{width}\" height=\"{height}\" fill=\"{background}\"/>");
    let (card_width, card_height) = (f64::from(width), f64::from(height));
    let Some(face) = faces.first() else {
        let square = card_height * NO_FONT_MARK;
        if let Some(mark) = mark {
            parts.push_str(&nested(
                mark,
                (card_width - square) / 2.0,
                (card_height - square) / 2.0,
                square,
            )?);
        }
        return Ok(format!(
            "{}{parts}</svg>\n",
            open(card_width, card_height, name)
        ));
    };
    let room = f64::from(width.saturating_sub(2 * CARD_SIDE));
    let mut name_size = card_height * CARD_NAME;
    let mut tag_size = card_height * CARD_TAG;
    name_size *= (room / faces_width(faces, name, name_size)?.max(1.0)).min(1.0);
    tag_size *= (room / faces_width(faces, tagline, tag_size)?.max(1.0)).min(1.0);
    let cap = face.cap_height() / f64::from(face.upm());
    let mark_side = if mark.is_some() {
        card_height * CARD_MARK
    } else {
        0.0
    };
    let gap_mark = if mark.is_some() { name_size * 0.6 } else { 0.0 };
    let gap_tag = if tagline.is_empty() {
        0.0
    } else {
        tag_size * 1.2
    };
    let tag_block = if tagline.is_empty() {
        0.0
    } else {
        tag_size * cap
    };
    let block = mark_side + gap_mark + name_size * cap + gap_tag + tag_block;
    let top = (card_height - block) / 2.0;
    if let Some(mark) = mark {
        parts.push_str(&nested(
            mark,
            (card_width - mark_side) / 2.0,
            top,
            mark_side,
        )?);
    }
    let name_base = top + mark_side + gap_mark + name_size * cap;
    let name_x = (card_width - faces_width(faces, name, name_size)?) / 2.0;
    parts.push_str(&text_path(
        faces, name, name_size, name_x, name_base, colour,
    )?);
    let tag_x = (card_width - faces_width(faces, tagline, tag_size)?) / 2.0;
    parts.push_str(&text_path(
        faces,
        tagline,
        tag_size,
        tag_x,
        name_base + gap_tag + tag_size * cap,
        colour,
    )?);
    Ok(format!(
        "{}{parts}</svg>\n",
        open(card_width, card_height, name)
    ))
}

/// The `<picture>` for the top of a README, with paths from the repository root.
#[must_use]
pub fn readme_header(name: &str, width: i32) -> String {
    let light = format!("{KIT_DIR}/{BANNER_FILE}");
    let dark = format!("{KIT_DIR}/{BANNER_DARK_FILE}");
    format!(
        "<picture>\n  <source media=\"(prefers-color-scheme: dark)\" srcset=\"{dark}\">\n  <img alt=\"{}\" \
         src=\"{light}\" width=\"{width}\">\n</picture>\n",
        html_escape(name)
    )
}

/// Every banner output; `None` when the kit has neither a mark nor a usable font file.
///
/// # Errors
///
/// A mark is not a usable SVG, the font cannot draw the text, or the brand lacks its default-language text.
pub fn render(
    kit: &Path,
    brand: &Brand,
    light_mark: Option<&str>,
    dark_mark: Option<&str>,
) -> Result<Option<Banners>, BannerError> {
    let faces = banner_faces(kit, brand);
    if light_mark.is_none() && faces.is_empty() {
        return Ok(None);
    }
    let language = &brand.default_language;
    let name = brand
        .name
        .get(language)
        .ok_or_else(|| BannerError::NoText(language.clone()))?;
    let tagline = brand
        .tagline
        .get(language)
        .ok_or_else(|| BannerError::NoText(language.clone()))?;
    let colour = |theme| text_colour(brand, theme).ok_or(BannerError::NoRoles);
    let (light, width) = banner_svg(light_mark, &faces, name, tagline, &colour(Theme::Light)?)?;
    let (dark, _) = banner_svg(dark_mark, &faces, name, tagline, &colour(Theme::Dark)?)?;
    let background_role = brand
        .roles
        .get(&brand.icons.background_role)
        .ok_or(BannerError::NoRoles)?;
    let background = normalise_hex(&background_role.light).to_uppercase();
    let mut cards = Vec::new();
    for (w, h) in SOCIAL_SIZES {
        cards.push(Card {
            path: format!("{GENERATED_DIR}/png/social-{w}x{h}.png"),
            svg: card_svg(
                light_mark,
                &faces,
                name,
                tagline,
                (w, h),
                &background,
                &colour(Theme::Light)?,
            )?,
            width: w,
            height: h,
        });
    }
    let texts = vec![
        (BANNER_FILE.to_owned(), light),
        (BANNER_DARK_FILE.to_owned(), dark),
        (HEADER_FILE.to_owned(), readme_header(name, width)),
    ];
    Ok(Some(Banners { texts, cards }))
}

/// The banner text on GitHub's light and dark page (normal text, 4.5:1); empty when no text is drawn.
#[must_use]
pub fn contrast_rows(kit: &Path, brand: &Brand) -> Vec<ContrastRow> {
    if load_face(kit, brand).is_none() {
        return Vec::new();
    }
    let Some(role) = text_role(brand) else {
        return Vec::new();
    };
    let required = threshold(PairKind::Text, PairLevel::Aa);
    let mut rows = Vec::new();
    for (theme, page) in GITHUB {
        let Some(colour) = text_colour(brand, theme) else {
            continue;
        };
        let (Some(fg), Some(bg)) = (Rgb::parse(&colour), Rgb::parse(page)) else {
            continue;
        };
        let value = ratio(fg, bg);
        let name = match theme {
            Theme::Light => "light",
            Theme::Dark => "dark",
        };
        rows.push(ContrastRow {
            theme,
            fg: format!("banner {role}"),
            bg: format!("GitHub {name}"),
            fg_hex: colour,
            bg_hex: page.to_owned(),
            kind: PairKind::Text,
            level: PairLevel::Aa,
            ratio: value,
            required,
            passes_declared: value >= required,
            passes_aa: value >= required,
            passes_aaa: value >= threshold(PairKind::Text, PairLevel::Aaa),
            use_: format!("README banner text on GitHub's {name} page"),
        });
    }
    rows
}

// endregion

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "test code")]
mod tests {
    use super::*;

    #[test]
    fn a_character_of_another_subset_is_drawn_from_it() {
        let full = [Face::from_bytes(PINNED_FONT).unwrap()];
        let mut latin = Face::from_bytes(PINNED_FONT).unwrap();
        latin.glyphs.forget('b');
        let split = [latin, Face::from_bytes(PINNED_FONT).unwrap()];
        let draw = |faces: &[Face]| banner_svg(None, faces, "b", "", "#000000").unwrap();
        assert_eq!(draw(&split), draw(&full));
    }
}
