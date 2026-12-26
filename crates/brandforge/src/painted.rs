//! The colours an SVG really paints, as the renderer (`usvg`) resolves them: defaults, names, inheritance, opacity.
//! What it cannot resolve is named, never guessed.

use std::sync::LazyLock;

use regex::Regex;
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{self, Group, Node, Paint};
use roxmltree::{Document, ParsingOptions};

/// Less opaque than this is not seen at all.
const UNSEEN: f64 = 0.05;
/// The properties that hold a colour.
const PROPERTIES: [&str; 4] = ["fill", "stroke", "stop-color", "color"];

static DECLARATION: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?:^|[{;\s])(fill|stroke|stop-color|color)\s*:\s*([^;{}]+)").ok()
});
static COMMENT: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?s)/\*.*?\*/").ok());

/// One colour on the canvas and how opaque it is, 0 to 1.
#[derive(Debug, Clone, Copy)]
pub struct Painted {
    pub rgb: [u8; 3],
    pub alpha: f64,
}

/// The edge, in px, of the square a drawing is rendered into to see whether it shows at all: a small favicon.
const SEEN_AT: u16 = 32;
/// Less paint than this many opaque pixels' worth at [`SEEN_AT`] is a speck nobody sees.
const LEAST_PIXELS: u32 = 4;

/// Why there are no colours to judge.
#[derive(Debug)]
pub enum Unjudged {
    /// The drawing shows nothing: nothing is painted, or no visible paint comes out of the renderer.
    Blank,
    /// The colours are not all known, for this reason.
    Unknown(String),
    /// The text is not an SVG at all (the master checks report that).
    Unreadable,
}

/// Every painted colour of `svg`.
///
/// # Errors
///
/// Why there are no colours to judge. An animated drawing whose still frame shows nothing is [`Unjudged::Unknown`],
/// never [`Unjudged::Blank`].
pub fn colours(svg: &str) -> Result<Vec<Painted>, Unjudged> {
    let options = ParsingOptions {
        allow_dtd: true,
        ..ParsingOptions::default()
    };
    let document = Document::parse_with_options(svg, options).map_err(|_| Unjudged::Unreadable)?;
    if let Some(reason) = unresolved(&document) {
        return Err(Unjudged::Unknown(reason));
    }
    let tree =
        usvg::Tree::from_str(svg, &usvg::Options::default()).map_err(|_| Unjudged::Unreadable)?;
    let mut found = Vec::new();
    walk(tree.root(), 1.0, &mut found).map_err(Unjudged::Unknown)?;
    if found.is_empty() || !shows(&tree) {
        return Err(if animated(&document) {
            Unjudged::Unknown("it is animated and its still frame shows nothing".to_owned())
        } else {
            Unjudged::Blank
        });
    }
    Ok(found)
}

/// Whether `tree`, fitted into a square of [`SEEN_AT`] px, leaves enough paint to be seen.
fn shows(tree: &usvg::Tree) -> bool {
    let edge = u32::from(SEEN_AT);
    let Some(mut pixmap) = Pixmap::new(edge, edge) else {
        return true;
    };
    let size = tree.size();
    let scale = f32::from(SEEN_AT) / size.width().max(size.height());
    resvg::render(
        tree,
        Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let paint: u32 = pixmap
        .pixels()
        .iter()
        .map(|pixel| u32::from(pixel.alpha()))
        .sum();
    paint >= LEAST_PIXELS * u32::from(u8::MAX)
}

/// Whether the drawing moves by itself, by SMIL elements or CSS keyframes.
fn animated(document: &Document<'_>) -> bool {
    document
        .descendants()
        .filter(roxmltree::Node::is_element)
        .any(|node| match node.tag_name().name() {
            "animate" | "animateMotion" | "animateTransform" | "set" => true,
            "style" => node
                .children()
                .filter_map(|child| child.text())
                .any(|text| text.contains("@keyframes")),
            _ => false,
        })
}

/// What the renderer would drop or replace by a default without saying: an unknown colour value, `currentColor` with
/// no `color` set, and text (there are no fonts). `None` when there is nothing of the kind.
fn unresolved(document: &Document<'_>) -> Option<String> {
    let mut sheet: Vec<(String, String)> = Vec::new();
    for node in document.descendants().filter(roxmltree::Node::is_element) {
        match node.tag_name().name() {
            "text" => return Some("it holds text that is not outlined".to_owned()),
            "style" => {
                let text: String = node.children().filter_map(|child| child.text()).collect();
                declarations(&text, &mut sheet);
            }
            _ => {}
        }
    }
    let elements = || document.descendants().filter(roxmltree::Node::is_element);
    // Which elements a sheet's `color` reaches is not worked out: it counts for all of them.
    let sheet_colour = sets_colour(&sheet);
    let anywhere = sheet_colour || elements().any(|node| sets_colour(&declared_on(node)));
    sheet
        .iter()
        .find_map(|(property, value)| outside(property, value, anywhere))
        .or_else(|| {
            elements().find_map(|node| {
                // `color` is inherited: only the element itself and its ancestors count.
                let coloured = sheet_colour
                    || node
                        .ancestors()
                        .any(|above| sets_colour(&declared_on(above)));
                declared_on(node)
                    .iter()
                    .find_map(|(property, value)| outside(property, value, coloured))
            })
        })
}

/// The colour declarations of the element's own attributes.
fn declared_on(node: roxmltree::Node<'_, '_>) -> Vec<(String, String)> {
    let mut declared = Vec::new();
    for attribute in node.attributes().filter(|a| a.namespace().is_none()) {
        if attribute.name() == "style" {
            declarations(attribute.value(), &mut declared);
        } else if PROPERTIES.contains(&attribute.name()) {
            declared.push((attribute.name().to_owned(), attribute.value().to_owned()));
        }
    }
    declared
}

/// A declared value without `!important`.
fn plain(value: &str) -> &str {
    value.split('!').next().unwrap_or_default().trim()
}

/// True when the declarations give `color` a value of their own.
fn sets_colour(declared: &[(String, String)]) -> bool {
    declared.iter().any(|(property, value)| {
        property == "color"
            && !plain(value).eq_ignore_ascii_case("currentColor")
            && !plain(value).eq_ignore_ascii_case("inherit")
    })
}

/// Why the renderer cannot know the colour of a declaration; `coloured` says whether `color` is set for it.
fn outside(property: &str, value: &str, coloured: bool) -> Option<String> {
    let value = plain(value);
    let host_sets_it = value.eq_ignore_ascii_case("currentColor") && !coloured;
    let known = matches!(
        svgtypes::Paint::from_str(value),
        Ok(paint) if !matches!(
            paint,
            svgtypes::Paint::ContextFill | svgtypes::Paint::ContextStroke
        )
    );
    (host_sets_it || !known).then(|| format!("the colour `{property}: {value}` is set outside it"))
}

/// The colour declarations of a style sheet or a `style` attribute.
fn declarations(css: &str, out: &mut Vec<(String, String)>) {
    let (Some(comment), Some(declaration)) = (COMMENT.as_ref(), DECLARATION.as_ref()) else {
        return;
    };
    let css = comment.replace_all(css, " ");
    out.extend(declaration.captures_iter(&css).filter_map(|found| {
        Some((
            found.get(1)?.as_str().to_owned(),
            found.get(2)?.as_str().to_owned(),
        ))
    }));
}

/// Add what the children of `group` paint. Masks, clip paths and unused definitions are not children.
fn walk(group: &Group, opacity: f64, out: &mut Vec<Painted>) -> Result<(), String> {
    if !group.filters().is_empty() {
        return Err("a filter may change its colours".to_owned());
    }
    for node in group.children() {
        match node {
            Node::Group(child) => walk(child, opacity * f64::from(child.opacity().get()), out)?,
            Node::Path(path) if path.is_visible() => {
                if let Some(fill) = path.fill() {
                    add(fill.paint(), opacity * f64::from(fill.opacity().get()), out)?;
                }
                if let Some(stroke) = path.stroke() {
                    add(
                        stroke.paint(),
                        opacity * f64::from(stroke.opacity().get()),
                        out,
                    )?;
                }
            }
            Node::Path(_) => {}
            _ => return Err("it holds an image or text".to_owned()),
        }
    }
    Ok(())
}

fn add(paint: &Paint, opacity: f64, out: &mut Vec<Painted>) -> Result<(), String> {
    let mut one = |colour: usvg::Color, alpha: f64| {
        if alpha >= UNSEEN {
            out.push(Painted {
                rgb: [colour.red, colour.green, colour.blue],
                alpha,
            });
        }
    };
    let stops = match paint {
        Paint::Color(colour) => {
            one(*colour, opacity);
            return Ok(());
        }
        Paint::LinearGradient(gradient) => gradient.stops(),
        Paint::RadialGradient(gradient) => gradient.stops(),
        Paint::Pattern(_) => return Err("it is painted with a pattern".to_owned()),
    };
    for stop in stops {
        one(stop.color(), opacity * f64::from(stop.opacity().get()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Unjudged, colours};

    fn svg(body: &str) -> String {
        format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 64 64\">{body}</svg>")
    }

    #[test]
    fn a_colour_set_elsewhere_does_not_resolve_current_colour() {
        for body in [
            r##"<g color="#FFFFFF"/><rect width="64" height="64" fill="currentColor"/>"##,
            r##"<g color="currentColor"><rect width="64" height="64" fill="currentColor"/></g>"##,
        ] {
            let found = colours(&svg(body));
            assert!(matches!(found, Err(Unjudged::Unknown(_))), "{body}");
        }
        let inherited =
            r##"<g color="#10231F"><rect width="64" height="64" fill="currentColor"/></g>"##;
        assert!(colours(&svg(inherited)).is_ok());
    }
}
