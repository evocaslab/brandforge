//! The colours an SVG really paints, as the renderer (`usvg`) resolves them: defaults, names, inheritance, opacity.
//! What it cannot resolve is named, never guessed.

use std::sync::LazyLock;

use regex::Regex;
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

/// Every painted colour of `svg`.
///
/// # Errors
///
/// Why the colours are not all known. `None` when the text is not an SVG at all (the master checks report that).
pub fn colours(svg: &str) -> Result<Vec<Painted>, Option<String>> {
    if let Some(reason) = unresolved(svg).map_err(|_| None)? {
        return Err(Some(reason));
    }
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).map_err(|_| None)?;
    let mut found = Vec::new();
    walk(tree.root(), 1.0, &mut found).map_err(Some)?;
    if found.is_empty() {
        return Err(Some("nothing in it is painted".to_owned()));
    }
    Ok(found)
}

/// What the renderer would drop or replace by a default without saying: an unknown colour value, `currentColor` with
/// no `color` set, and text (there are no fonts). `Ok(None)` when there is nothing of the kind.
fn unresolved(svg: &str) -> Result<Option<String>, roxmltree::Error> {
    let options = ParsingOptions {
        allow_dtd: true,
        ..ParsingOptions::default()
    };
    let document = Document::parse_with_options(svg, options)?;
    let mut declared: Vec<(String, String)> = Vec::new();
    for node in document.descendants().filter(roxmltree::Node::is_element) {
        match node.tag_name().name() {
            "text" => return Ok(Some("it holds text that is not outlined".to_owned())),
            "style" => {
                let text: String = node.children().filter_map(|child| child.text()).collect();
                declarations(&text, &mut declared);
            }
            _ => {}
        }
        for attribute in node.attributes().filter(|a| a.namespace().is_none()) {
            if attribute.name() == "style" {
                declarations(attribute.value(), &mut declared);
            } else if PROPERTIES.contains(&attribute.name()) {
                declared.push((attribute.name().to_owned(), attribute.value().to_owned()));
            }
        }
    }
    let coloured = declared.iter().any(|(property, _)| property == "color");
    Ok(declared.iter().find_map(|(property, value)| {
        let value = value.split('!').next().unwrap_or_default().trim();
        let host_sets_it = value.eq_ignore_ascii_case("currentColor") && !coloured;
        let known = matches!(
            svgtypes::Paint::from_str(value),
            Ok(paint) if !matches!(
                paint,
                svgtypes::Paint::ContextFill | svgtypes::Paint::ContextStroke
            )
        );
        (host_sets_it || !known)
            .then(|| format!("the colour `{property}: {value}` is set outside it"))
    }))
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
