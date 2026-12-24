//! `init --light --preview`: one page with colour and shape options for a light mark, at 16, 32 and 200 px, light and
//! dark. It loads nothing from the network and writes no kit.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use crate::banner::html_escape;
use crate::build::dark_mapping;
use crate::light::shapes;
use crate::load::parse_brand;
use crate::model::Brand;
use crate::scaffold::write_file;
use crate::sketch::Shape;
use crate::svgtools::recolour;

/// The page, in the project directory.
pub const OPTIONS_FILE: &str = "brandforge-options.html";
/// How a page this module wrote begins, so another file of that name is left alone.
const MARKER: &str = "<!DOCTYPE html>\n<!-- brandforge preview -->\n";
/// Brand colours that carry white letters and read as links on a white page.
const COLOURS: [&str; 6] = [
    "#0B7285", "#1D4ED8", "#6D28D9", "#BE185D", "#B45309", "#15803D",
];

/// What the options are made of.
#[derive(Debug, Clone)]
pub struct Options<'a> {
    pub name: &'a str,
    pub tagline: &'a str,
    pub colour: Option<&'a str>,
    pub letters: Option<&'a str>,
    pub shape: Option<Shape>,
}

/// The kit one option would be.
fn option(values: &Options, colour: &str, shape: Shape) -> Result<Brand, String> {
    // A JSON string is a YAML double-quoted one.
    let quoted = |text: &str| serde_json::Value::from(text).to_string();
    let mut mark = format!("colour: {}, shape: {}", quoted(colour), shape.name());
    if let Some(letters) = values.letters {
        mark = mark + ", letters: " + &quoted(letters);
    }
    let text = format!(
        "schema: 1\nprofile: library\nname: {}\ntagline: {}\nmark: {{{mark}}}\n",
        quoted(values.name),
        quoted(values.tagline),
    );
    parse_brand(&text, None).map_err(|error| error.to_string())
}

/// The mark, its favicon sizes and its dark look, on a light and on a dark panel.
fn panels(brand: &Brand) -> Result<String, String> {
    let drawn = |id: &str| {
        let asset = brand.assets.iter().find(|asset| asset.id == id);
        asset
            .and_then(|asset| Some((asset, brand.made.get(&asset.path)?)))
            .ok_or_else(|| format!("no generated {id}"))
    };
    let mut out = String::new();
    for theme in ["light", "dark"] {
        let _ = write!(out, "<div class=\"{theme}\">");
        for (id, size) in [("mark", 200), ("mark", 32), ("small-mark", 16)] {
            let (asset, svg) = drawn(id)?;
            let svg = if theme == "dark" {
                recolour(svg, &dark_mapping(brand, Some(asset)))
            } else {
                svg.clone()
            };
            out.push_str(&svg.trim_end().replacen(
                "<svg ",
                &format!("<svg width=\"{size}\" height=\"{size}\" "),
                1,
            ));
        }
        out.push_str("</div>");
    }
    Ok(out)
}

/// The page with every option: one row per colour, one cell per shape.
///
/// # Errors
///
/// The colour does not read on white, or the letters cannot be drawn.
pub fn page(values: &Options) -> Result<String, String> {
    let shapes: Vec<Shape> = values
        .shape
        .map_or_else(|| shapes().to_vec(), |shape| vec![shape]);
    let colours: Vec<&str> = values
        .colour
        .into_iter()
        .chain(COLOURS.into_iter().filter(|colour| {
            values
                .colour
                .is_none_or(|own| !own.eq_ignore_ascii_case(colour))
        }))
        .collect();
    let name = html_escape(values.name);
    let mut out = format!(
        "{MARKER}<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{name}: mark options</title>\n\
         <style>body{{font-family:system-ui,sans-serif;margin:24px}}figure{{display:inline-block;margin:0 16px 24px 0}}\
         figure div{{display:flex;align-items:flex-end;gap:12px;padding:16px}}.light{{background:#FFFFFF}}\
         .dark{{background:#0D1117}}figure{{border:1px solid #888}}figcaption{{padding:8px 16px}}</style>\n\
         </head>\n<body>\n<h1>{name}: mark options</h1>\n\
         <p>200, 32 and 16 px, light and dark. Put the line under an option into <code>brand.yaml</code>.</p>\n"
    );
    for colour in colours {
        let _ = writeln!(out, "<h2>{}</h2>", html_escape(colour));
        for shape in &shapes {
            let brand = option(values, colour, *shape)?;
            let _ = writeln!(
                out,
                "<figure>{}<figcaption><code>mark: {{colour: \"{}\", shape: {}}}</code></figcaption></figure>",
                panels(&brand)?,
                html_escape(colour),
                shape.name()
            );
        }
    }
    out.push_str("</body>\n</html>\n");
    Ok(out)
}

/// Write the page into `directory`; another file of that name stays unless `force`.
///
/// # Errors
///
/// As [`page`], or the file cannot be written.
pub fn write(directory: &Path, force: bool, values: &Options) -> Result<PathBuf, String> {
    let text = page(values)?;
    let path = directory.join(OPTIONS_FILE);
    let have = fs::read(&path).ok();
    if have
        .as_ref()
        .is_some_and(|have| !force && !have.starts_with(MARKER.as_bytes()))
    {
        return Err(format!(
            "{}: not a preview page; move it away or pass --force",
            path.display()
        ));
    }
    if have.as_deref() != Some(text.as_bytes()) {
        write_file(&path, text.as_bytes()).map_err(|error| error.to_string())?;
    }
    Ok(path)
}
