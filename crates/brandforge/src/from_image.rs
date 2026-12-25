//! `brandforge init --from-image <png>`: start a kit from a raster logo.
//!
//! The dominant colours of the PNG are mapped to roles (paper, surface, ink, muted, primary, accent), the pairs the
//! kit will use are proposed and every one is adjusted until it passes WCAG AA in both themes, so `check` passes
//! at once. The masters are a draft: traced with `vtracer` or `potrace` when one is on `PATH`, else a plain
//! placeholder disc. Either way the asset labels and `brand.yaml` say "draft, redraw" until a person redraws them.
//!
//! The PNG is decoded by `tiny-skia` (`Pixmap::decode_png`, already part of `resvg`), so no new crate is needed.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use regex::Regex;
use resvg::tiny_skia::Pixmap;

use crate::banner::html_escape;
use crate::bootstrap::Guess;
use crate::colour::{Rgb, delta_e, ratio};
use crate::load::{BRAND_FILE, KIT_DIR};
use crate::raster::png_size;
use crate::scaffold::{SAMPLE, ScaffoldError, join, write_file};

/// A pixel counts as a colour of the logo from this alpha on (0 to 255).
const OPAQUE: u8 = 128;
/// Largest minus smallest channel from which a colour counts as chromatic (a brand colour, not grey).
const CHROMA: u8 = 48;
/// A second brand colour must differ from the first by at least this CIEDE2000 distance.
const DISTINCT: f64 = 25.0;
/// Targets with a small margin over the WCAG limits (4.5, 3 and 7), so rounding never fails a check.
const TEXT: f64 = 4.55;
const UI: f64 = 3.05;
const AAA: f64 = 7.05;
const TRACERS: [&str; 2] = ["vtracer", "potrace"];

/// Pixels of one 4-bit-per-channel bucket.
#[derive(Default)]
struct Bucket {
    count: u32,
    sum: [u64; 3],
}

/// The distinct colours of the picture, most frequent first.
fn dominant(pixmap: &Pixmap) -> Vec<(Rgb, u32)> {
    let mut buckets: BTreeMap<[u8; 3], Bucket> = BTreeMap::new();
    for pixel in pixmap.pixels() {
        let colour = pixel.demultiply();
        if colour.alpha() < OPAQUE {
            continue;
        }
        let channels = [colour.red(), colour.green(), colour.blue()];
        let bucket = buckets.entry(channels.map(|c| c >> 4)).or_default();
        bucket.count += 1;
        for (sum, channel) in bucket.sum.iter_mut().zip(channels) {
            *sum += u64::from(channel);
        }
    }
    let mut found: Vec<(Rgb, u32)> = buckets
        .into_values()
        .map(|bucket| {
            let mean = bucket
                .sum
                .map(|sum| u8::try_from(sum / u64::from(bucket.count)).unwrap_or(u8::MAX));
            (Rgb(mean), bucket.count)
        })
        .collect();
    found.sort_by_key(|(colour, count)| (std::cmp::Reverse(*count), colour.0));
    found
}

fn chroma(colour: Rgb) -> u8 {
    let [r, g, b] = colour.0;
    r.max(g).max(b) - r.min(g).min(b)
}

/// The byte nearest to `value` (clamped to 0..=255), without a lossy cast.
fn byte(value: f64) -> u8 {
    (0..=u8::MAX)
        .min_by(|a, b| {
            (f64::from(*a) - value)
                .abs()
                .total_cmp(&(f64::from(*b) - value).abs())
        })
        .unwrap_or_default()
}

/// `from` moved `amount` (0 to 1) towards `to`.
fn mix(from: Rgb, to: Rgb, amount: f64) -> Rgb {
    let [fr, fg, fb] = from.0;
    let [tr, tg, tb] = to.0;
    let one = |a: u8, b: u8| byte(f64::from(a) + (f64::from(b) - f64::from(a)) * amount);
    Rgb([one(fr, tr), one(fg, tg), one(fb, tb)])
}

const BLACK: Rgb = Rgb([0, 0, 0]);
const WHITE: Rgb = Rgb([255, 255, 255]);

/// `colour` moved away from the background in 5 % steps until it reaches `target` against it.
fn reach(colour: Rgb, background: Rgb, target: f64) -> Rgb {
    let goal = if background.luminance() > 0.5 {
        BLACK
    } else {
        WHITE
    };
    (0..=20)
        .map(|step| mix(colour, goal, f64::from(step) / 20.0))
        .find(|candidate| ratio(*candidate, background) >= target)
        .unwrap_or(goal)
}

/// The best of `options` on `background` (the first on a tie).
fn best_on(options: [Rgb; 4], background: Rgb) -> Rgb {
    options
        .into_iter()
        .max_by(|a, b| ratio(*a, background).total_cmp(&ratio(*b, background)))
        .unwrap_or(WHITE)
}

/// One theme's values.
struct Theme {
    paper: Rgb,
    surface: Rgb,
    ink: Rgb,
    muted: Rgb,
    primary: Rgb,
    on_primary: Rgb,
    accent: Option<Rgb>,
}

/// How the primary colour is used as text or as a graphic.
#[derive(Clone, Copy)]
enum Use {
    Text,
    Ui,
}

impl Use {
    const fn target(self) -> f64 {
        match self {
            Self::Text => TEXT,
            Self::Ui => UI,
        }
    }
}

/// What the image told: both themes, how the primary colour is used and the notes.
struct Palette {
    light: Theme,
    dark: Theme,
    primary_use: Use,
    notes: Vec<String>,
}

fn light_theme(colours: &[(Rgb, u32)], notes: &mut Vec<String>) -> (Theme, Use) {
    let paper = colours
        .iter()
        .find(|(colour, _)| colour.luminance() > 0.85 && chroma(*colour) < CHROMA)
        .map_or(WHITE, |(colour, _)| *colour);
    let mut chromatic = colours
        .iter()
        .map(|(colour, _)| *colour)
        .filter(|colour| chroma(*colour) >= CHROMA);
    let found = chromatic.next();
    let mut primary = found.unwrap_or(Rgb([0x0F, 0x76, 0x6E]));
    if found.is_none() {
        notes.push("primary: no colour in the image, the sample teal #0F766E stays".to_owned());
    }
    let accent = chromatic.find(|colour| delta_e(*colour, primary) >= DISTINCT);
    let primary_use = match ratio(primary, paper) {
        r if r >= TEXT => Use::Text,
        r if r >= UI => Use::Ui,
        _ => {
            primary = reach(primary, paper, UI);
            notes.push(format!(
                "primary: darkened to {} to reach 3:1 on the paper",
                primary.hex()
            ));
            Use::Ui
        }
    };
    let ink = reach(mix(primary, BLACK, 0.85), paper, AAA);
    let surface = mix(paper, primary, 0.06);
    let muted = reach(reach(mix(ink, paper, 0.35), surface, TEXT), paper, TEXT);
    let on_primary = best_on([paper, ink, WHITE, BLACK], primary);
    let accent = accent.map(|colour| reach(colour, paper, UI));
    (
        Theme {
            paper,
            surface,
            ink,
            muted,
            primary,
            on_primary,
            accent,
        },
        primary_use,
    )
}

fn dark_theme(light: &Theme, primary_use: Use) -> Theme {
    let paper = mix(light.primary, BLACK, 0.9);
    let surface = mix(light.primary, BLACK, 0.82);
    let ink = reach(mix(light.primary, WHITE, 0.9), surface, AAA);
    let muted = reach(reach(mix(ink, paper, 0.35), surface, TEXT), paper, TEXT);
    let primary = reach(
        mix(light.primary, WHITE, 0.6),
        surface,
        primary_use.target(),
    );
    let on_primary = best_on([paper, ink, WHITE, BLACK], primary);
    let accent = light
        .accent
        .map(|colour| reach(mix(colour, WHITE, 0.6), surface, UI));
    Theme {
        paper,
        surface,
        ink,
        muted,
        primary,
        on_primary,
        accent,
    }
}

fn palette(pixmap: &Pixmap) -> Palette {
    let colours = dominant(pixmap);
    let mut notes = Vec::new();
    let (light, primary_use) = light_theme(&colours, &mut notes);
    notes.insert(0, format!("primary: {}", light.primary.hex()));
    if let Some(accent) = light.accent {
        notes.insert(1, format!("accent: {}", accent.hex()));
    }
    let dark = dark_theme(&light, primary_use);
    Palette {
        light,
        dark,
        primary_use,
        notes,
    }
}

/// A name from the file name: `acme-labs.png` is "Acme Labs".
fn name_from(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let words: Vec<String> = stem
        .split(['-', '_', ' '])
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut letters = word.chars();
            letters.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(letters).collect()
            })
        })
        .collect();
    if words.is_empty() {
        "Example Org".to_owned()
    } else {
        words.join(" ")
    }
}

fn quoted(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".to_owned())
}

fn role(name: &str, light: Rgb, dark: Rgb, meaning: &str) -> String {
    format!(
        "  {name}: {{light: \"{}\", dark: \"{}\", meaning: {{en: {}}}}}\n",
        light.hex(),
        dark.hex(),
        quoted(meaning)
    )
}

fn brand_yaml(name: &str, palette: &Palette, traced: bool) -> String {
    let (light, dark) = (&palette.light, &palette.dark);
    let mut roles = String::new();
    roles += &role("paper", light.paper, dark.paper, "Page background");
    roles += &role("surface", light.surface, dark.surface, "Cards and panels");
    roles += &role("ink", light.ink, dark.ink, "Body text");
    roles += &role("muted", light.muted, dark.muted, "Secondary text");
    roles += &role(
        "primary",
        light.primary,
        dark.primary,
        "Brand colour for links and marks",
    );
    roles += &role(
        "on-primary",
        light.on_primary,
        dark.on_primary,
        "Text on a primary fill",
    );
    let mut pairs = String::from(
        "  - {fg: ink, bg: paper, kind: text, level: aaa, use: Body text on the page}\n\
         \x20 - {fg: ink, bg: surface, kind: text, level: aa, use: Body text on a card}\n\
         \x20 - {fg: muted, bg: paper, kind: text, level: aa, use: Secondary text on the page}\n\
         \x20 - {fg: muted, bg: surface, kind: text, level: aa, use: Secondary text on a card}\n\
         \x20 - {fg: on-primary, bg: primary, kind: text, level: aa, use: Button label}\n",
    );
    pairs += match palette.primary_use {
        Use::Text => "  - {fg: primary, bg: paper, kind: text, level: aa, use: Links and labels}\n",
        Use::Ui => {
            "  - {fg: primary, bg: paper, kind: ui, level: aa, use: Marks and active indicators}\n"
        }
    };
    if let (Some(l), Some(d)) = (light.accent, dark.accent) {
        roles += &role("accent", l, d, "Rare highlight from the logo");
        pairs += "  - {fg: accent, bg: paper, kind: ui, level: aa, use: Highlight on the page}\n";
    }
    let label = if traced {
        "(draft, traced from the PNG, redraw)"
    } else {
        "(draft placeholder, redraw)"
    };
    let name_q = quoted(name);
    let mut text = format!(
        "# Started by `brandforge init --from-image`. The colours come from the PNG; the masters are a DRAFT:\n\
         # redraw them as clean vectors (smooth strokes, a 16-unit grid), then drop \"draft\" from the labels.\n\
         schema: 1\nprofile: web\n\n\
         languages:\n  - {{code: en, label: EN, name: English}}\ndefault_language: en\n\n\
         name:\n  en: {name_q}\n\
         tagline:\n  en: \"Replace with the tagline.\"\n\
         mission:\n  en: \"Replace with the mission.\"\n\
         vision:\n  en: \"Replace with the vision.\"\n\n\
         # Colours proposed from the PNG; every pair below passes WCAG AA in both themes.\n\
         roles:\n{roles}\n\
         pairs:\n{pairs}\n"
    );
    text += "fonts:\n  sans:\n    family: Inter\n    fallback: [system-ui, Segoe UI, Roboto, Helvetica Neue, Arial, sans-serif]\n    license: OFL-1.1\n    note: Latin, Latin-1 and Cyrillic (self-host the files).\n    license_file: legal/OFL-Inter.txt\n    files:\n      - {path: fonts/inter-regular-subset.woff2, weight: 400}\n      - {path: fonts/inter-semibold-subset.woff2, weight: 600}\n\n";
    let _ = write!(
        text,
        "assets:\n  - {{id: mark, form: mark, path: masters/mark.svg, label: {{en: {}}}}}\n  - {{id: circle-safe, form: circle-safe, path: masters/circle-safe.svg, label: {{en: {}}}}}\n\n",
        quoted(&format!("Mark {label}")),
        quoted(&format!("Avatar, circle-safe {label}")),
    );
    text += "budgets:\n  svg_bytes: 65536\n\nicons:\n  background_role: paper\n\n";
    let _ = write!(
        text,
        "legal:\n  owner: {name_q}\n  artwork_license: LicenseRef-All-Rights-Reserved\n  license_file: legal/all-rights-reserved.txt\n  trademark:\n    en: {}\n",
        quoted(&format!(
            "{name} and the {name} mark are trademarks of {name}. Do not use them in a way that suggests endorsement."
        ))
    );
    text
}

/// A plain disc in the primary colour: the placeholder when nothing can trace the PNG.
fn placeholder(primary: Rgb, name: &str) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 64 64\" role=\"img\" aria-label=\"{label}\"><title>{label}</title><circle cx=\"32\" cy=\"32\" r=\"22\" fill=\"{}\"/></svg>",
        primary.hex(),
        label = html_escape(name),
    )
}

/// The tracer's output file, a path nobody else uses.
fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("brandforge-trace-{}-{name}", std::process::id()))
}

fn run_tool(command: &mut Command) -> bool {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// A PBM (text) bitmap of the logo's ink: the pixels that are neither transparent nor the paper.
fn bitmap(pixmap: &Pixmap, paper: Rgb) -> String {
    let mut out = format!("P1\n{} {}\n", pixmap.width(), pixmap.height());
    let width = usize::try_from(pixmap.width()).unwrap_or(1).max(1);
    for row in pixmap.pixels().chunks(width) {
        let line: Vec<&str> = row
            .iter()
            .map(|pixel| {
                let colour = pixel.demultiply();
                let rgb = Rgb([colour.red(), colour.green(), colour.blue()]);
                if colour.alpha() >= OPAQUE && delta_e(rgb, paper) > 20.0 {
                    "1"
                } else {
                    "0"
                }
            })
            .collect();
        out += &line.join(" ");
        out.push('\n');
    }
    out
}

/// `vtracer` on the PNG itself.
fn run_vtracer(png: &Path, output: &Path) -> bool {
    run_tool(
        Command::new("vtracer")
            .arg("--input")
            .arg(png)
            .arg("--output")
            .arg(output),
    )
}

/// `potrace` on a one-colour bitmap of the logo.
fn run_potrace(pixmap: &Pixmap, paper: Rgb, output: &Path) -> bool {
    let pbm = temp_path("in.pbm");
    let wrote = fs::write(&pbm, bitmap(pixmap, paper)).is_ok();
    let ok = wrote
        && run_tool(
            Command::new("potrace")
                .arg("--svg")
                .arg("--output")
                .arg(output)
                .arg(&pbm),
        );
    let _ = fs::remove_file(&pbm);
    ok
}

/// Trace the PNG with `vtracer`, or `potrace`; the tool's name and the SVG text.
fn trace(png: &Path, pixmap: &Pixmap, palette: &Palette) -> Option<(&'static str, String)> {
    let output = temp_path("out.svg");
    let traced = TRACERS.iter().find_map(|tool| {
        let ok = if *tool == "vtracer" {
            run_vtracer(png, &output)
        } else {
            run_potrace(pixmap, palette.light.paper, &output)
        };
        let svg = fs::read_to_string(&output).ok().filter(|_| ok);
        let _ = fs::remove_file(&output);
        svg.map(|svg| (*tool, svg))
    })?;
    let (tool, svg) = traced;
    let svg = if tool == "potrace" {
        svg.replace("#000000", &palette.light.primary.hex())
    } else {
        svg
    };
    Some((tool, svg))
}

/// The traced SVG with a `viewBox` (tracers often write only `width` and `height`); `None` when it is not usable.
fn fit(svg: &str, width: u32, height: u32, name: &str) -> Option<String> {
    // Not `roxmltree`'s default parser: it refuses the DOCTYPE `potrace` writes.
    crate::svgtools::parse(svg).ok()?;
    if svg.contains("<script") {
        return None;
    }
    let pattern = Regex::new(r"<svg\b[^>]*>").ok()?;
    // Only the root element is kept: `check` reads the DOCTYPE's address as an external reference.
    let svg = svg.get(pattern.find(svg)?.start()..)?;
    let open = pattern.find(svg)?;
    let mut tag = open.as_str().to_owned();
    if !tag.contains("viewBox") {
        tag = tag.replacen("<svg", &format!("<svg viewBox=\"0 0 {width} {height}\""), 1);
    }
    if !tag.contains("role=") {
        tag = tag.replacen(
            "<svg",
            &format!("<svg role=\"img\" aria-label=\"{}\"", html_escape(name)),
            1,
        );
    }
    let title = format!("<title>{}</title>", html_escape(name));
    Some(svg.replacen(open.as_str(), &format!("{tag}{title}"), 1))
}

/// The traced mark inside a 64-unit square with a margin, so a circle crop cuts nothing.
fn circle_safe(mark: &str, name: &str) -> Option<String> {
    let open = Regex::new(r"<svg\b[^>]*>").ok()?.find(mark)?;
    let view = Regex::new(r#"viewBox="([^"]+)""#)
        .ok()?
        .captures(open.as_str())?
        .get(1)?
        .as_str()
        .to_owned();
    let inner = mark.get(open.end()..)?.trim_end().strip_suffix("</svg>")?;
    let numbers: Vec<f64> = view
        .split([' ', ','])
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse().ok())
        .collect();
    let [min_x, min_y, width, height] = numbers[..] else {
        return None;
    };
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let scale = 36.0 / width.max(height);
    let shift_x = scale.mul_add(-(min_x + width / 2.0), 32.0);
    let shift_y = scale.mul_add(-(min_y + height / 2.0), 32.0);
    Some(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 64 64\" role=\"img\" aria-label=\"{}\"><g transform=\"translate({shift_x:.4} {shift_y:.4}) scale({scale:.6})\">{inner}</g></svg>",
        html_escape(name),
    ))
}

/// Create `<target>/brand/` from the PNG at `source`.
///
/// # Errors
///
/// [`ScaffoldError`] when a kit is there and `force` is off, the PNG cannot be read or decoded, or a file cannot be
/// written.
pub fn from_image(
    source: &Path,
    target: &Path,
    force: bool,
    name: Option<&str>,
) -> Result<Guess, ScaffoldError> {
    let kit = join(target, KIT_DIR);
    if kit.join(BRAND_FILE).exists() && !force {
        return Err(ScaffoldError::Exists(kit.join(BRAND_FILE)));
    }
    let bytes = fs::read(source).map_err(|error| ScaffoldError::Io(source.to_path_buf(), error))?;
    let invalid = |why: String| ScaffoldError::Invalid(format!("{}: {why}", source.display()));
    let (width, height) = png_size(&bytes).map_err(|error| invalid(error.to_string()))?;
    let pixmap = Pixmap::decode_png(&bytes).map_err(|error| invalid(error.to_string()))?;
    let name = name.map_or_else(|| name_from(source), str::to_owned);
    let palette = palette(&pixmap);
    let mut notes = palette.notes.clone();

    let traced = trace(source, &pixmap, &palette).and_then(|(tool, svg)| {
        let mark = fit(&svg, width, height, &name)?;
        let safe = circle_safe(&mark, &name)?;
        Some((tool, mark, safe))
    });
    let (mark, safe) = if let Some((tool, mark, safe)) = &traced {
        notes.push(format!(
            "masters: traced with {tool}, marked draft (redraw: smooth the outline to a few clean strokes)"
        ));
        (mark.clone(), safe.clone())
    } else {
        notes.push(format!(
            "masters: no tracer ({}) on PATH, a placeholder disc is written and marked draft (redraw it)",
            TRACERS.join(" or ")
        ));
        let disc = placeholder(palette.light.primary, &name);
        (disc.clone(), disc)
    };
    notes.push(format!(
        "name: {name} (from the file name; edit it, and the texts)"
    ));
    notes.push(
        "fonts are the sample's Inter; tagline, mission and vision are placeholders".to_owned(),
    );

    let mut written = Vec::new();
    for (path, content) in SAMPLE {
        if path.starts_with("fonts/") || path.starts_with("legal/") {
            let file = kit.join(path);
            write_file(&file, content)?;
            written.push(file);
        }
    }
    let files = [
        (
            BRAND_FILE.to_owned(),
            brand_yaml(&name, &palette, traced.is_some()),
        ),
        ("masters/mark.svg".to_owned(), mark),
        ("masters/circle-safe.svg".to_owned(), safe),
    ];
    for (path, content) in files {
        let file = kit.join(path);
        write_file(&file, content.as_bytes())?;
        written.push(file);
    }
    Ok(Guess { written, notes })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_come_from_the_file_stem() {
        assert_eq!(name_from(Path::new("/x/acme-labs.png")), "Acme Labs");
        assert_eq!(name_from(Path::new("logo_2.png")), "Logo 2");
        assert_eq!(name_from(Path::new(".png")), ".png");
    }

    #[test]
    fn reach_moves_away_from_the_background() {
        let grey = Rgb([150, 150, 150]);
        assert!(ratio(reach(grey, WHITE, TEXT), WHITE) >= TEXT);
        assert!(ratio(reach(grey, BLACK, TEXT), BLACK) >= TEXT);
    }

    #[test]
    fn mix_ends_are_the_colours() {
        let a = Rgb([10, 20, 30]);
        assert_eq!(mix(a, WHITE, 0.0), a);
        assert_eq!(mix(a, WHITE, 1.0), WHITE);
    }

    #[test]
    fn a_missing_viewbox_is_added() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><path d="M0 0"/></svg>"#;
        let fixed = fit(svg, 10, 10, "A").unwrap_or_default();
        assert!(fixed.contains(r#"viewBox="0 0 10 10""#), "{fixed}");
        assert!(fit("<svg", 1, 1, "A").is_none());
        assert!(fit("<svg><script/></svg>", 1, 1, "A").is_none());
    }
}
