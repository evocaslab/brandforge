//! `brandforge dev sketch`: three geometric monogram candidates from a brief (letters, shape, palette), written as
//! `development:` variants with a contact sheet.
//!
//! The letters are outlines of the Inter semibold subset compiled into the binary (OFL, the file `init` ships), so
//! the same brief gives the same bytes on every machine and no SVG needs a font. Every mark sits on a 64-unit tile.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use crate::banner::html_escape;
use crate::build::dark_mapping;
use crate::colour::Rgb;
use crate::glyphs::{Glyphs, num};
use crate::model::Brand;
use crate::scaffold::PINNED_FONT;
use crate::svgtools::{self, normalise_hex, recolour, scan_safety};

/// The side of the grid tile.
const TILE: f64 = 64.0;
const MAX_LETTERS: usize = 3;

/// The tile behind the letters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    Circle,
    Square,
    Rounded,
    Hexagon,
    /// Two opposite corners round, two almost sharp.
    Leaf,
    /// Flat top, pointed foot.
    Shield,
}

impl Shape {
    /// The word `brand.yaml` and the command line use.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Circle => "circle",
            Self::Square => "square",
            Self::Rounded => "rounded",
            Self::Hexagon => "hexagon",
            Self::Leaf => "leaf",
            Self::Shield => "shield",
        }
    }
}

/// The colours of a brief, each `#RRGGBB`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    pub base: String,
    pub letters: String,
    pub accent: String,
}

/// One candidate: its variant id, its label and its SVG.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub id: &'static str,
    pub label: &'static str,
    pub svg: String,
}

/// `base,letters[,accent]`, each a role name (its light value) or `#RRGGBB`; the accent defaults to the letters.
///
/// # Errors
///
/// The wrong number of entries, or one that is neither a role of the kit nor a hex colour.
pub fn palette(brand: &Brand, spec: &str) -> Result<Palette, String> {
    let colour = |entry: &str| -> Result<String, String> {
        let entry = entry.trim();
        let value = brand
            .roles
            .get(entry)
            .map_or(entry, |role| role.light.as_str());
        let hex = normalise_hex(value);
        if value.starts_with('#') && Rgb::parse(&hex).is_some() {
            Ok(hex)
        } else {
            Err(format!(
                "--palette: {entry:?} is not a role of this kit or a #RRGGBB colour"
            ))
        }
    };
    let (base, letters, accent) = match spec.split(',').collect::<Vec<_>>().as_slice() {
        [base, letters] => (*base, *letters, *letters),
        [base, letters, accent] => (*base, *letters, *accent),
        _ => return Err("--palette wants base,letters or base,letters,accent".to_owned()),
    };
    Ok(Palette {
        base: colour(base)?,
        letters: colour(letters)?,
        accent: colour(accent)?,
    })
}

/// The tile of `shape`, `inset` units inside the grid, with `paint` as its presentation attributes.
pub(crate) fn tile(shape: Shape, inset: f64, paint: &str) -> String {
    let (low, high, side, mid) = (inset, TILE - inset, TILE - 2.0 * inset, TILE / 2.0);
    match shape {
        Shape::Circle => format!(
            "<circle cx=\"{0}\" cy=\"{0}\" r=\"{1}\" {paint}/>",
            num(mid),
            num(side / 2.0)
        ),
        Shape::Square | Shape::Rounded => {
            let radius = if shape == Shape::Rounded {
                14.0 - inset
            } else {
                0.0
            };
            format!(
                "<rect x=\"{0}\" y=\"{0}\" width=\"{1}\" height=\"{1}\" rx=\"{2}\" {paint}/>",
                num(low),
                num(side),
                num(radius)
            )
        }
        Shape::Hexagon => {
            // Pointed top and bottom; the flat sides are `side * cos 30` apart.
            let half = side / 2.0 * 0.866;
            let quarter = side / 4.0;
            format!(
                "<path d=\"M{mid} {top}L{right} {upper}V{lower}L{mid} {bottom}L{left} {lower}V{upper}Z\" {paint}/>",
                mid = num(mid),
                top = num(low),
                bottom = num(high),
                left = num(mid - half),
                right = num(mid + half),
                upper = num(mid - quarter),
                lower = num(mid + quarter),
            )
        }
        Shape::Leaf => {
            let (large, small) = (26.0 - inset, (4.0 - inset).max(0.0));
            format!(
                "<path d=\"M{a} {l}H{c}A{r} {r} 0 0 1 {h} {d}V{b}A{s} {s} 0 0 1 {b} {h}H{d}A{r} {r} 0 0 1 {l} {c}V{a}\
                 A{s} {s} 0 0 1 {a} {l}Z\" {paint}/>",
                a = num(low + small),
                b = num(high - small),
                c = num(high - large),
                d = num(low + large),
                l = num(low),
                h = num(high),
                r = num(large),
                s = num(small),
            )
        }
        Shape::Shield => {
            // The sides stand as far apart as a circle's chord near its middle, so it weighs as much as the others.
            let (left, right) = (low + 4.0, high - 4.0);
            let radius = 8.0 - inset / 2.0;
            format!(
                "<path d=\"M{a} {top}H{b}A{r} {r} 0 0 1 {right} {c}V34C{right} 49 {e} 58 {mid} {bottom}C{f} 58 {left} \
                 49 {left} 34V{c}A{r} {r} 0 0 1 {a} {top}Z\" {paint}/>",
                a = num(left + radius),
                b = num(right - radius),
                c = num(low + radius),
                e = num(mid + 14.0),
                f = num(mid - 14.0),
                left = num(left),
                right = num(right),
                mid = num(mid),
                top = num(low),
                bottom = num(high),
                r = num(radius),
            )
        }
    }
}

/// The letters as one path, centred on (32, `middle`) and fitted into `width` x `height`.
pub(crate) fn monogram(
    face: &Glyphs,
    letters: &str,
    (width, height): (f64, f64),
    middle: f64,
    colour: &str,
) -> Result<String, String> {
    let cap = face.cap_height() / f64::from(face.upm());
    let unit = face.width(letters, 1.0).map_err(|error| error.0)?;
    // Whole-unit font sizes and a half-unit origin keep the drawing on the grid.
    let size = (width / unit).min(height / cap).floor();
    let snap = |value: f64| (value * 2.0).round() / 2.0;
    let x = snap((TILE - unit * size) / 2.0);
    let baseline = snap(middle + cap * size / 2.0);
    let path = face
        .path(letters, size, x, baseline)
        .map_err(|error| error.0)?;
    Ok(format!("<path fill=\"{colour}\" d=\"{path}\"/>"))
}

/// The three candidates of a brief, each within `budget` bytes and clean of the SVG safety findings.
///
/// # Errors
///
/// The letters are not 1 to 3 characters the pinned font has, or a candidate fails a check.
pub fn candidates(
    letters: &str,
    shape: Shape,
    palette: &Palette,
    budget: u64,
) -> Result<Vec<Candidate>, String> {
    let face = Glyphs::from_bytes(PINNED_FONT).map_err(|error| error.0)?;
    let count = letters.chars().count();
    if count == 0 || count > MAX_LETTERS || letters.chars().any(char::is_whitespace) {
        return Err(format!("--letters wants 1 to {MAX_LETTERS} characters"));
    }
    if let Some(ch) = letters.chars().find(|ch| !face.has(*ch)) {
        return Err(format!(
            "--letters: the pinned font has no glyph for {ch:?}"
        ));
    }
    let Palette {
        base,
        letters: ink,
        accent,
    } = palette;
    let fill = format!("fill=\"{base}\"");
    let ring = format!("fill=\"{ink}\" stroke=\"{base}\" stroke-width=\"4\"");
    let solid = tile(shape, 0.0, &fill) + &monogram(&face, letters, (40.0, 26.0), 32.0, ink)?;
    let outline = tile(shape, 2.0, &ring) + &monogram(&face, letters, (36.0, 24.0), 32.0, base)?;
    let bar = tile(shape, 0.0, &fill)
        + &monogram(&face, letters, (38.0, 22.0), 29.0, ink)?
        + &format!("<rect x=\"20\" y=\"44\" width=\"24\" height=\"4\" fill=\"{accent}\"/>");
    let label = html_escape(letters);
    [
        ("solid", "Solid tile", solid),
        ("ring", "Outlined tile", outline),
        ("bar", "Tile with bar", bar),
    ]
    .into_iter()
    .map(|(id, name, body)| {
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 64 64\" role=\"img\" aria-label=\"{label}\">\
             <title>{label}</title>{body}</svg>\n"
        );
        if let Some(issue) = scan_safety(&svg).first() {
            return Err(format!("{id}: {}", issue.message));
        }
        svgtools::parse(&svg).map_err(|error| format!("{id}: {error}"))?;
        if u64::try_from(svg.len()).is_ok_and(|size| size > budget) {
            return Err(format!(
                "{id}: {} bytes is over the budget of {budget} bytes",
                svg.len()
            ));
        }
        Ok(Candidate {
            id,
            label: name,
            svg,
        })
    })
    .collect()
}

/// A script-free page that loads nothing: every candidate on light and dark at 128, 32 and 16 px.
#[must_use]
pub fn contact_sheet(brand: &Brand, title: &str, candidates: &[Candidate]) -> String {
    let mapping = dark_mapping(brand, None);
    let mut rows = String::new();
    for candidate in candidates {
        let dark = recolour(&candidate.svg, &mapping);
        let name = html_escape(candidate.label);
        // Writing to a `String` cannot fail.
        let _ = write!(rows, "<section><h2>{name}</h2>");
        for (theme, text) in [("light", &candidate.svg), ("dark", &dark)] {
            let data = STANDARD.encode(text.as_bytes());
            let _ = write!(rows, "<div class=\"{theme}\">");
            for size in [128, 32, 16] {
                let _ = write!(
                    rows,
                    "<img src=\"data:image/svg+xml;base64,{data}\" width=\"{size}\" height=\"{size}\" \
                     alt=\"{name}, {theme}, {size} px\">"
                );
            }
            rows.push_str("</div>");
        }
        rows.push_str("</section>\n");
    }
    let title = html_escape(title);
    format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{title}</title>\
         <style>body{{font:14px system-ui,sans-serif;margin:24px;background:#f4f4f5;color:#18181b}}\
         div{{display:flex;gap:16px;align-items:center;padding:16px}}.light{{background:#fff}}\
         .dark{{background:#18181b}}</style></head>\n<body><h1>{title}</h1>\n{rows}</body></html>\n"
    )
}

/// Write `text` to `kit/rel`, only when its bytes change.
///
/// # Errors
///
/// The file or its directory cannot be written.
pub fn write_file(kit: &Path, rel: &str, text: &str) -> Result<(), String> {
    let path = kit.join(rel);
    if fs::read(&path).is_ok_and(|have| have == text.as_bytes()) {
        return Ok(());
    }
    let failed = |error: std::io::Error| format!("cannot write {rel}: {error}");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(failed)?;
    }
    crate::safe_write::write(path, text).map_err(failed)
}
