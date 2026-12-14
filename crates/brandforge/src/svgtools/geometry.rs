//! How far the drawn shapes reach from the centre, and the master's background tile.

use std::sync::LazyLock;

use regex::Regex;

use super::path::{PathError, path_points};
use super::xml::{Element, leading_number, local, numbers, strip, view_box};
use super::{normalise_hex, starts_a_name};

/// A first shape this wide and tall (fraction of the viewBox), with more on top, is a tile.
pub const TILE_COVER: f64 = 0.8;

const SKIP_TAGS: [&str; 10] = [
    "defs", "style", "mask", "clipPath", "symbol", "title", "desc", "metadata", "marker", "pattern",
];
const SHAPES: [&str; 5] = ["rect", "circle", "ellipse", "polygon", "path"];

static STYLE_FILL: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"fill[\s\x1c-\x1f]*:[\s\x1c-\x1f]*([^;]+)").ok());
static HEX_FILL: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new("^#(?:[0-9A-Fa-f]{3}){1,2}$").ok());

/// Python's `math.hypot` of two numbers (`vector_norm` in `CPython`'s `mathmodule.c`), which is more exact than
/// `f64::hypot` and can differ from it in the last bit.
fn hypot(x: f64, y: f64) -> f64 {
    let (x, y) = (x.abs(), y.abs());
    let max = x.max(y);
    if x.is_infinite() || y.is_infinite() {
        return f64::INFINITY;
    }
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }
    if max == 0.0 {
        return max;
    }
    if max < f64::MIN_POSITIVE {
        return f64::MIN_POSITIVE * hypot(x / f64::MIN_POSITIVE, y / f64::MIN_POSITIVE);
    }
    // `frexp`: max = m * 2^exponent with m in [0.5, 1).
    let exponent = (max.to_bits() >> 52) & 0x7ff;
    let scale = if exponent < 2045 {
        f64::from_bits((2045 - exponent) << 52)
    } else {
        // 2^-1023 and 2^-1024 are subnormal.
        f64::from_bits(1 << (2096 - exponent))
    };
    let (mut sum, mut low, mut carry) = (1.0_f64, 0.0_f64, 0.0_f64);
    let mut add = |a: f64, b: f64| {
        let product = a * b;
        let next = sum + product;
        low += a.mul_add(b, -product);
        carry += (sum - next) + product;
        sum = next;
        (sum, low + carry)
    };
    add(x * scale, x * scale);
    let (total, rest) = add(y * scale, y * scale);
    let root = (total - 1.0 + rest).sqrt();
    let (total, rest) = add(-root, root);
    let correction = total - 1.0 + rest;
    (root + correction / (2.0 * root)) / scale
}

/// Farthest reach of the drawn shapes from a centre, and what could not be measured.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Extent {
    pub centre: (f64, f64),
    pub reach: f64,
    pub unverified: Vec<String>,
}

impl Extent {
    #[must_use]
    pub fn new(centre: (f64, f64)) -> Self {
        Self {
            centre,
            ..Self::default()
        }
    }

    pub fn point(&mut self, x: f64, y: f64, pad: f64) {
        self.reach = self
            .reach
            .max(hypot(x - self.centre.0, y - self.centre.1) + pad);
    }

    pub fn disc(&mut self, cx: f64, cy: f64, radius: f64, pad: f64) {
        self.reach = self
            .reach
            .max(hypot(cx - self.centre.0, cy - self.centre.1) + radius + pad);
    }
}

fn num(element: &Element, name: &str) -> f64 {
    element.get(name).and_then(leading_number).unwrap_or(0.0)
}

fn pairs(element: &Element) -> Vec<(f64, f64)> {
    numbers(element.get("points").unwrap_or_default())
        .chunks_exact(2)
        .map(|pair| (pair[0], pair[1]))
        .collect()
}

#[derive(Clone, Copy)]
struct Stroke<'a> {
    paint: Option<&'a str>,
    width: Option<&'a str>,
}

impl<'a> Stroke<'a> {
    fn with(self, element: &'a Element) -> Self {
        Self {
            paint: element.get("stroke").or(self.paint),
            width: element.get("stroke-width").or(self.width),
        }
    }

    fn pad(self) -> f64 {
        if self.paint.unwrap_or("none") == "none" {
            return 0.0;
        }
        leading_number(self.width.unwrap_or("1")).map_or(0.5, |width| width / 2.0)
    }
}

fn walk(
    element: &Element,
    extent: &mut Extent,
    view: [f64; 4],
    inherited: Stroke<'_>,
) -> Result<(), PathError> {
    let stroke = inherited.with(element);
    let tag = local(&element.tag);
    if SKIP_TAGS.contains(&tag) {
        return Ok(());
    }
    if element.get("transform").is_some_and(|t| !t.is_empty()) {
        extent.unverified.push(format!("<{tag}> has a transform"));
        return Ok(());
    }
    if let Err(error) = measure(tag, element, extent, view, stroke.pad()) {
        if !error.is_value_error() {
            return Err(error);
        }
        extent.unverified.push(format!("<{tag}> {error}"));
    }
    for child in &element.children {
        walk(child, extent, view, stroke)?;
    }
    Ok(())
}

fn measure(
    tag: &str,
    element: &Element,
    extent: &mut Extent,
    view: [f64; 4],
    pad: f64,
) -> Result<(), PathError> {
    let [left, top, width, height] = view;
    let points = match tag {
        "rect" => {
            let [x, y, w, h] = ["x", "y", "width", "height"].map(|name| num(element, name));
            // A full-bleed background fills the canvas by design.
            if x <= left && y <= top && x + w >= left + width && y + h >= top + height {
                return Ok(());
            }
            vec![(x, y), (x + w, y), (x, y + h), (x + w, y + h)]
        }
        "circle" => {
            extent.disc(
                num(element, "cx"),
                num(element, "cy"),
                num(element, "r"),
                pad,
            );
            return Ok(());
        }
        "ellipse" => {
            let radius = num(element, "rx").max(num(element, "ry"));
            extent.disc(num(element, "cx"), num(element, "cy"), radius, pad);
            return Ok(());
        }
        "line" => vec![
            (num(element, "x1"), num(element, "y1")),
            (num(element, "x2"), num(element, "y2")),
        ],
        "polygon" | "polyline" => pairs(element),
        "path" => path_points(element.get("d").unwrap_or_default())?,
        "use" | "image" | "text" | "switch" => {
            extent
                .unverified
                .push(format!("<{tag}> cannot be measured"));
            return Ok(());
        }
        _ => return Ok(()),
    };
    for (x, y) in points {
        extent.point(x, y, pad);
    }
    Ok(())
}

/// Farthest reach from the viewBox centre of the visible shapes; `None` when the SVG has no viewBox.
///
/// # Errors
///
/// Path data Python fails on without reporting it ([`PathError::NumberAfterClose`]).
pub fn measure_extent(root: &Element) -> Result<Option<Extent>, PathError> {
    let Some(view) = view_box(root) else {
        return Ok(None);
    };
    let mut extent = Extent::new((view[0] + view[2] / 2.0, view[1] + view[3] / 2.0));
    let inherited = Stroke {
        paint: None,
        width: None,
    }
    .with(root);
    for child in &root.children {
        walk(child, &mut extent, view, inherited)?;
    }
    Ok(Some(extent))
}

/// The `fill` of an element's `style`, when it sets one.
fn style_fill(style: &str) -> Option<&str> {
    let regex = STYLE_FILL.as_ref()?;
    let mut at = 0;
    loop {
        let captures = regex.captures_at(style, at)?;
        let start = captures.get(0)?.start();
        if starts_a_name(style, start) {
            return captures.get(1).map(|found| found.as_str());
        }
        at = start + 1; // the match begins with `f`
    }
}

/// The painted shapes in drawing order, each with its own or inherited `fill`.
fn shapes<'a>(element: &'a Element, inherited: &'a str, found: &mut Vec<(&'a Element, &'a str)>) {
    let fill = style_fill(element.get("style").unwrap_or_default())
        .map_or_else(|| element.get("fill").unwrap_or(inherited), strip);
    let tag = local(&element.tag);
    if SKIP_TAGS.contains(&tag) {
        return;
    }
    if SHAPES.contains(&tag) || ["line", "polyline", "text", "use", "image"].contains(&tag) {
        found.push((element, fill));
    }
    for child in &element.children {
        shapes(child, fill, found);
    }
}

/// `max` and `min` as Python's: the first item stays unless a later one is beyond it.
fn span(values: impl Iterator<Item = f64> + Clone) -> f64 {
    let max = values.clone().reduce(|a, b| if b > a { b } else { a });
    let min = values.reduce(|a, b| if b < a { b } else { a });
    max.unwrap_or_default() - min.unwrap_or_default()
}

/// Width and height of a shape's bounding box (transforms ignored); (0, 0) when it cannot be measured.
fn size(element: &Element) -> Result<(f64, f64), PathError> {
    let both = |a: &str, b: &str| (num(element, a), num(element, b));
    let points = match local(&element.tag) {
        "rect" => return Ok(both("width", "height")),
        "circle" => {
            let diameter = 2.0 * num(element, "r");
            return Ok((diameter, diameter));
        }
        "ellipse" => {
            let (rx, ry) = both("rx", "ry");
            return Ok((2.0 * rx, 2.0 * ry));
        }
        "polygon" => pairs(element),
        _ => match path_points(element.get("d").unwrap_or_default()) {
            Ok(points) => points,
            Err(error) if error.is_value_error() => Vec::new(),
            Err(error) => return Err(error),
        },
    };
    Ok((
        span(points.iter().map(|p| p.0)),
        span(points.iter().map(|p| p.1)),
    ))
}

/// The hex fill of the master's background tile; `None` when its first shape is not one.
///
/// # Errors
///
/// As [`measure_extent`].
pub fn tile_fill(root: &Element) -> Result<Option<String>, PathError> {
    let view = view_box(root);
    let mut found = Vec::new();
    shapes(root, "#000000", &mut found);
    // A tile has something drawn on it.
    let (Some(view), [(first, fill), _, ..]) = (view, found.as_slice()) else {
        return Ok(None);
    };
    if !SHAPES.contains(&local(&first.tag))
        || !HEX_FILL.as_ref().is_some_and(|hex| hex.is_match(fill))
    {
        return Ok(None);
    }
    let (width, height) = size(first)?;
    if width < TILE_COVER * view[2] || height < TILE_COVER * view[3] {
        return Ok(None);
    }
    Ok(Some(normalise_hex(fill)))
}
