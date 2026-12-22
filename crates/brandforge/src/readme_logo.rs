//! `brandforge readme-logo`: the logo files a README needs beyond what `build` writes, their `<picture>` snippets,
//! the rewrite to tag-pinned absolute URLs for package registries, and the checks on the set.
//!
//! `build` already writes the static light and dark logo (`generated/banner.svg`, `banner-dark.svg`) and the social
//! card (`generated/png/social-1280x640.png`); this module reuses them and writes into `<kit>/readme-logo/` (outside
//! `generated/`, which `build` prunes): animated light and dark SVGs, a 2x PNG on an opaque plate, a GIF when the
//! animation is a preset, and two snippets. What each place renders: `docs/readme-logo.md`.
//!
//! - A logo is the banner composition (mark, name, tagline as paths); a designed lockup asset is not used for the
//!   static files.
//! - `resvg` applies no CSS animation, so GIF frames are plain rules per instant from
//!   [`crate::still::static_rules`], which only reads the `animation:` presets. Hand-written CSS or SMIL, and presets
//!   `resvg` draws wrong, give no GIF.
//! - GIF: `gif` 0.13.3, `Frame::from_rgba_speed` (needs its `color_quant` feature), delay in 1/100 s.

use std::fs;
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::sync::LazyLock;

use regex::{Captures, Regex};
use resvg::tiny_skia::Pixmap;

use crate::animation::{self, with_style};
use crate::assets;
use crate::banner::{self, BANNER_DARK_FILE, BANNER_FILE, banner_svg, html_escape};
use crate::build::{self, dark_version, read_master};
use crate::load::{find_kit, load_brand};
use crate::lockup;
use crate::model::{Animation, Asset, Brand, Form, Preset, Theme};
use crate::raster;
use crate::sheet;
use crate::still;
use crate::svgtools::{inner_and_box, normalise_hex, scan_safety};

pub const DIR: &str = "readme-logo";
pub const ANIMATED_FILE: &str = "readme-logo/logo-animated.svg";
pub const ANIMATED_DARK_FILE: &str = "readme-logo/logo-animated-dark.svg";
pub const FALLBACK_FILE: &str = "readme-logo/logo-fallback-2x.png";
pub const GIF_FILE: &str = "readme-logo/logo-animated.gif";
pub const SNIPPET_FILE: &str = "readme-logo/snippet.md";
pub const SNIPPET_ANIMATED_FILE: &str = "readme-logo/snippet-animated.md";
const SOCIAL_FILE: &str = "generated/png/social-1280x640.png";

/// Size budgets in bytes. The social one is GitHub's documented upload limit; the others are this tool's own.
pub const SVG_BUDGET: usize = 100_000;
pub const RASTER_BUDGET: usize = 200_000;
pub const SOCIAL_BUDGET: usize = 1_000_000;

/// Space around the logo on the opaque plate, px at 1x.
const PAD: u32 = 16;
const PLATE_RADIUS: u32 = 12;
const FADE: &str = "@media (prefers-reduced-motion:no-preference){:root{animation:bf-in .8s ease-out both}\
                    @keyframes bf-in{from{opacity:0}}}";

static HANDLER: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r#"<[^>]*\son[a-z]+\s*=\s*["']"#).ok());
static SCHEME: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"@media\s*\(\s*prefers-color-scheme\s*:\s*(dark|light)\s*\)\s*\{").ok()
});
/// `src=` / `srcset=` attributes and Markdown images.
static IMAGE_REF: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r#"(?P<attr>\b(?:src|srcset)\s*=\s*)(?P<q>["'])(?P<value>[^"']*)["']|(?P<md>!\[[^\]]*\]\(\s*)(?P<target>[^)\s]+)"#,
    )
    .ok()
});

/// Why the logo set cannot be made.
#[derive(Debug)]
pub struct LogoError(pub String);

impl std::fmt::Display for LogoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LogoError {}

fn fail(what: impl std::fmt::Display) -> LogoError {
    LogoError(what.to_string())
}

/// The files of the set and the findings.
#[derive(Debug, Default)]
pub struct LogoSet {
    /// Kit-relative path and bytes.
    pub files: Vec<(&'static str, Vec<u8>)>,
    /// Failed checks; empty when the set passes.
    pub problems: Vec<String>,
    /// What was left out and what stands in for it.
    pub notes: Vec<String>,
}

/// The SVG as one colour scheme shows it: `@media (prefers-color-scheme: ..)` blocks of that scheme are unwrapped,
/// the others removed, so the file no longer follows the viewer's operating system.
#[must_use]
pub fn fixed_scheme(svg: &str, theme: Theme) -> String {
    let wanted = match theme {
        Theme::Light => "light",
        Theme::Dark => "dark",
    };
    let Some(scheme) = SCHEME.as_ref() else {
        return svg.to_owned();
    };
    let mut out = String::new();
    let mut rest = svg;
    while let Some(found) = scheme.captures(rest) {
        let (Some(whole), Some(name)) = (found.get(0), found.get(1)) else {
            break;
        };
        let body = &rest[whole.end()..];
        let mut depth = 1_u32;
        let close = body.char_indices().find(|&(_, ch)| {
            match ch {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            depth == 0
        });
        let Some((end, _)) = close else {
            break;
        };
        out.push_str(&rest[..whole.start()]);
        if name.as_str() == wanted {
            out.push_str(&body[..end]);
        }
        rest = &body[end + 1..];
    }
    out.push_str(rest);
    out
}

/// The first animated asset: a mark before anything else.
fn animated_asset(brand: &Brand) -> Option<&Asset> {
    let animated = || brand.assets.iter().filter(|a| assets::is_animated(a));
    animated()
        .find(|a| a.form != Form::Lockup)
        .or_else(|| animated().next())
}

/// The still drawing of an asset in one scheme (light master, or its dark version).
fn drawing(kit: &Path, brand: &Brand, asset: &Asset, theme: Theme) -> Result<String, LogoError> {
    let text = read_master(kit, &asset.path).map_err(fail)?;
    let master = lockup::drawn(kit, brand, asset, &text);
    let own_dark_block = SCHEME
        .as_ref()
        .is_some_and(|re| re.captures_iter(&master).any(|c| &c[1] == "dark"));
    if theme == Theme::Dark && (asset.dark_path.is_some() || !own_dark_block) {
        let dark = dark_version(kit, brand, asset, &master).map_err(fail)?;
        return Ok(fixed_scheme(&dark, Theme::Dark));
    }
    Ok(fixed_scheme(&master, theme))
}

/// The text the logo shows next to the mark.
struct Words<'a> {
    face: Option<banner::Face>,
    name: &'a str,
    tagline: &'a str,
}

impl<'a> Words<'a> {
    fn of(kit: &Path, brand: &'a Brand) -> Result<Self, LogoError> {
        let language = &brand.default_language;
        let text = |map: &'a indexmap::IndexMap<String, String>| {
            map.get(language)
                .map(String::as_str)
                .ok_or_else(|| fail(format!("no name or tagline in {language}")))
        };
        Ok(Self {
            face: banner::load_face(kit, brand),
            name: text(&brand.name)?,
            tagline: text(&brand.tagline)?,
        })
    }

    /// The banner composition around `mark`.
    fn compose(&self, brand: &Brand, mark: &str, theme: Theme) -> Result<String, LogoError> {
        let colour = banner::text_colour(brand, theme).ok_or_else(|| fail("no roles"))?;
        banner_svg(
            Some(mark),
            self.face.as_ref(),
            self.name,
            self.tagline,
            &colour,
        )
        .map(|(svg, _)| svg)
        .map_err(fail)
    }
}

/// `svg` centred on an opaque rectangle; returns it with its size at 1x.
fn plate(svg: &str, background: &str, radius: u32) -> Result<(String, u32, u32), LogoError> {
    let (width, height) = size_of(svg)?;
    let (inner, view) = inner_and_box(svg).map_err(fail)?;
    let (outer_w, outer_h) = (width + 2 * PAD, height + 2 * PAD);
    Ok((
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {outer_w} {outer_h}\" width=\"{outer_w}\" \
             height=\"{outer_h}\"><rect width=\"{outer_w}\" height=\"{outer_h}\" rx=\"{radius}\" \
             fill=\"{background}\"/><svg x=\"{PAD}\" y=\"{PAD}\" width=\"{width}\" height=\"{height}\" \
             viewBox=\"{view}\">{inner}</svg></svg>"
        ),
        outer_w,
        outer_h,
    ))
}

/// The whole-pixel `width` and `height` of a banner's root element.
fn size_of(svg: &str) -> Result<(u32, u32), LogoError> {
    let root = svg.split_once('>').map_or(svg, |(open, _)| open);
    let read = |name: &str| {
        root.split_once(&format!(" {name}=\""))
            .and_then(|(_, rest)| rest.split_once('"'))
            .and_then(|(value, _)| value.parse::<u32>().ok())
            .ok_or_else(|| fail(format!("the logo has no whole-pixel {name}")))
    };
    Ok((read("width")?, read("height")?))
}

/// Only opacity and paint: `resvg` 0.45.1 ignores `pathLength` (so `draw-in` frames come out dashed), the CSS
/// `translate` property and angles written `deg`, so other presets would give wrong frames.
fn resvg_draws(spec: &Animation) -> bool {
    spec.parts
        .iter()
        .all(|part| matches!(part.preset, Preset::Fade | Preset::FadeOut | Preset::Colour))
}

/// The GIF of a preset animation on an opaque plate; `None` when there is none or its frames cannot be drawn.
fn gif_bytes(
    brand: &Brand,
    words: &Words<'_>,
    asset: &Asset,
    master: &str,
    background: &str,
) -> Result<Option<Vec<u8>>, LogoError> {
    let Some(spec) = asset.animation.as_ref().filter(|spec| resvg_draws(spec)) else {
        return Ok(None);
    };
    let count = (2..40_u32)
        .find(|n| f64::from(*n) >= spec.duration * 10.0)
        .unwrap_or(40);
    let delay = (2..u16::MAX)
        .find(|d| f64::from(*d) * f64::from(count) >= spec.duration * 100.0)
        .unwrap_or(10);
    let mut frames = Vec::new();
    for time in sheet::frame_times(spec, count).map_err(fail)? {
        // Plain rules for this instant, as the `still` frame is made: `resvg` runs no CSS animation.
        let rules = still::static_rules(&animation::motion_css(spec, master), time)
            .map_err(|e| fail(e.0))?;
        let mark = with_style(&animation::prepare(master, spec), &rules);
        let svg = if asset.form == Form::Lockup {
            mark
        } else {
            words.compose(brand, &mark, Theme::Light)?
        };
        let (plated, width, height) = plate(&svg, background, 0)?;
        let png = raster::render_png(&plated, width, height).map_err(fail)?;
        frames.push(Pixmap::decode_png(&png).map_err(fail)?);
    }
    let Some(first) = frames.first() else {
        return Ok(None);
    };
    if frames.iter().all(|frame| frame.data() == first.data()) {
        return Ok(None);
    }
    let width = u16::try_from(first.width()).map_err(fail)?;
    let height = u16::try_from(first.height()).map_err(fail)?;
    let mut encoder = gif::Encoder::new(Vec::new(), width, height, &[]).map_err(fail)?;
    if spec.repeat {
        encoder.set_repeat(gif::Repeat::Infinite).map_err(fail)?;
    }
    for pixmap in &frames {
        // Opaque plate: premultiplied and straight RGBA are the same.
        let mut rgba = pixmap.data().to_vec();
        let mut frame = gif::Frame::from_rgba_speed(width, height, &mut rgba, 10);
        frame.delay = delay;
        encoder.write_frame(&frame).map_err(fail)?;
    }
    encoder.into_inner().map(Some).map_err(fail)
}

/// The `<picture>` for the top of a README. `url` turns a kit-relative path into what the page loads.
#[must_use]
pub fn picture(
    name: &str,
    width: u32,
    dark: &str,
    light: &str,
    url: impl Fn(&str) -> String,
) -> String {
    format!(
        "<picture>\n  <source media=\"(prefers-color-scheme: dark)\" srcset=\"{}\">\n  <source \
         media=\"(prefers-color-scheme: light)\" srcset=\"{}\">\n  <img alt=\"{}\" src=\"{}\" \
         width=\"{width}\">\n</picture>\n",
        url(dark),
        url(light),
        html_escape(name),
        url(FALLBACK_FILE),
    )
}

fn check_svg(path: &str, svg: &str, problems: &mut Vec<String>) {
    for issue in scan_safety(svg) {
        problems.push(format!("{path}: {}", issue.message));
    }
    if HANDLER.as_ref().is_some_and(|re| re.is_match(svg)) {
        problems.push(format!("{path}: an event handler attribute"));
    }
}

fn check_budget(path: &str, bytes: usize, budget: usize, problems: &mut Vec<String>) {
    if bytes > budget {
        problems.push(format!("{path}: {bytes} bytes, over the {budget} budget"));
    }
}

/// Text contrast on GitHub's two page colours and on the fallback's plate.
fn check_contrast(kit: &Path, brand: &Brand, plate_colour: &str, problems: &mut Vec<String>) {
    for row in banner::contrast_rows(kit, brand) {
        if !row.passes_aa {
            problems.push(format!(
                "contrast {:.2}:1 of {} on {} is below {}:1",
                row.ratio, row.fg_hex, row.bg_hex, row.required
            ));
        }
    }
    let text =
        banner::text_colour(brand, Theme::Light).and_then(|hex| crate::colour::Rgb::parse(&hex));
    let back = crate::colour::Rgb::parse(plate_colour);
    if let (Some(text), Some(back)) = (text, back) {
        let ratio = crate::colour::ratio(text, back);
        if ratio < 4.5 {
            problems.push(format!(
                "contrast {ratio:.2}:1 of the text on the fallback plate is below 4.5:1"
            ));
        }
    }
}

/// What `build` wrote and this set reuses: the static banners and the social card must be there and current.
fn check_built(
    kit: &Path,
    brand: &Brand,
    set: &mut LogoSet,
) -> Result<(String, String), LogoError> {
    let planned = build::plan(kit, brand).map_err(fail)?;
    let mut banners = Vec::new();
    for rel in [BANNER_FILE, BANNER_DARK_FILE] {
        let text = planned
            .texts
            .get(rel)
            .ok_or_else(|| fail("no logo to draw: the kit has no mark and no usable font file"))?;
        if fs::read_to_string(kit.join(rel)).ok().as_deref() != Some(text) {
            set.problems.push(format!(
                "{rel}: missing or stale, run `brandforge build` first"
            ));
        }
        check_svg(rel, text, &mut set.problems);
        check_budget(rel, text.len(), SVG_BUDGET, &mut set.problems);
        banners.push(text.clone());
    }
    match fs::metadata(kit.join(SOCIAL_FILE)) {
        Ok(found) => check_budget(
            SOCIAL_FILE,
            usize::try_from(found.len()).unwrap_or(usize::MAX),
            SOCIAL_BUDGET,
            &mut set.problems,
        ),
        Err(_) => set.problems.push(format!(
            "{SOCIAL_FILE}: missing, run `brandforge build` first"
        )),
    }
    let dark = banners.pop().unwrap_or_default();
    Ok((banners.pop().unwrap_or_default(), dark))
}

/// The kit directory's name, which snippet paths start with.
fn kit_prefix(kit: &Path) -> String {
    let full = kit.canonicalize().unwrap_or_else(|_| kit.to_path_buf());
    full.file_name()
        .and_then(|name| name.to_str())
        .map_or_else(String::new, |name| format!("{name}/"))
}

/// Make the whole set in memory and check it.
///
/// # Errors
///
/// A master is missing or unusable, or the kit has nothing to draw.
pub fn plan(kit: &Path, brand: &Brand) -> Result<LogoSet, LogoError> {
    let mut set = LogoSet::default();
    let (light_banner, dark_banner) = check_built(kit, brand, &mut set)?;
    let words = Words::of(kit, brand)?;
    let background_role = brand
        .roles
        .get(&brand.icons.background_role)
        .ok_or_else(|| fail("no background role"))?;
    let background = normalise_hex(&background_role.light).to_uppercase();

    let moving = animated_asset(brand);
    let animate = |theme: Theme, banner: &str| -> Result<String, LogoError> {
        let Some(asset) = moving else {
            return Ok(with_style(&fixed_scheme(banner, theme), FADE));
        };
        let mut mark = drawing(kit, brand, asset, theme)?;
        if let Some(spec) = &asset.animation {
            mark = animation::render(&mark, spec).map_err(|e| fail(e.0))?;
        }
        if asset.form == Form::Lockup {
            Ok(mark)
        } else {
            words.compose(brand, &mark, theme)
        }
    };
    for (path, theme, banner) in [
        (ANIMATED_FILE, Theme::Light, &light_banner),
        (ANIMATED_DARK_FILE, Theme::Dark, &dark_banner),
    ] {
        let svg = animate(theme, banner)?;
        check_svg(path, &svg, &mut set.problems);
        check_budget(path, svg.len(), SVG_BUDGET, &mut set.problems);
        if !svg.contains("prefers-reduced-motion") {
            set.problems.push(format!("{path}: no reduced-motion rule"));
        }
        set.files.push((path, svg.into_bytes()));
    }

    let still = fixed_scheme(&light_banner, Theme::Light);
    let (plated, width, height) = plate(&still, &background, PLATE_RADIUS)?;
    let png = raster::render_png(&plated, width * 2, height * 2).map_err(fail)?;
    check_budget(FALLBACK_FILE, png.len(), RASTER_BUDGET, &mut set.problems);
    set.files.push((FALLBACK_FILE, png));

    let gif = match moving {
        Some(asset) => {
            let master = drawing(kit, brand, asset, Theme::Light)?;
            gif_bytes(brand, &words, asset, &master, &background)?
        }
        None => None,
    };
    match gif {
        Some(bytes) if bytes.len() <= RASTER_BUDGET => set.files.push((GIF_FILE, bytes)),
        Some(bytes) => set.notes.push(format!(
            "no GIF: {} bytes is over the {RASTER_BUDGET} budget; the PNG is the fallback",
            bytes.len()
        )),
        None => set.notes.push(
            "no GIF: only `animation:` parts using fade, fade-out or colour can be drawn frame by frame; the PNG is \
             the fallback"
                .to_owned(),
        ),
    }

    check_contrast(kit, brand, &background, &mut set.problems);

    let prefix = kit_prefix(kit);
    let url = |rel: &str| format!("{prefix}{rel}");
    for (path, dark, light) in [
        (SNIPPET_FILE, BANNER_DARK_FILE, BANNER_FILE),
        (SNIPPET_ANIMATED_FILE, ANIMATED_DARK_FILE, ANIMATED_FILE),
    ] {
        let text = picture(words.name, width, dark, light, url);
        set.files.push((path, text.into_bytes()));
    }
    Ok(set)
}

/// `OWNER/NAME` and a tag, as the base of pinned raw URLs.
///
/// # Errors
///
/// The repository is not `owner/name`, or the tag is a moving ref or has characters a URL path cannot carry.
pub fn raw_base(repo: &str, tag: &str) -> Result<String, LogoError> {
    let plain = |text: &str| {
        !text.is_empty()
            && !text.contains("..")
            && text
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.+".contains(c))
    };
    if !repo
        .split_once('/')
        .is_some_and(|(owner, name)| plain(owner) && plain(name))
    {
        return Err(fail(format!("--repo wants owner/name, not {repo}")));
    }
    if !plain(tag) || ["HEAD", "main", "master"].contains(&tag) {
        return Err(fail(format!("--tag wants a release tag, not {tag}")));
    }
    Ok(format!("https://raw.githubusercontent.com/{repo}/{tag}/"))
}

/// `path` as written in a file in folder `from`, as a path from the repository root; `None` when it leaves it.
fn from_root(from: &Path, path: &str) -> Option<String> {
    let joined = match path.strip_prefix('/') {
        Some(rooted) => PathBuf::from(rooted),
        None => from.join(path),
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in joined.components() {
        match part {
            Component::Normal(name) => parts.push(name.to_str()?),
            Component::ParentDir => {
                parts.pop()?;
            }
            Component::CurDir => {}
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(parts.join("/"))
}

/// Every relative image reference of a Markdown text made absolute under `base`. Links stay; fenced code stays.
/// `folder` is the file's folder relative to the repository root.
///
/// # Errors
///
/// A reference leaves the repository.
pub fn rewrite(text: &str, base: &str, folder: &Path) -> Result<String, LogoError> {
    let Some(images) = IMAGE_REF.as_ref() else {
        return Ok(text.to_owned());
    };
    let mut escaped = None;
    let mut absolute = |url: &str| -> String {
        let has_scheme = url
            .split(['/', '?', '#'])
            .next()
            .is_some_and(|head| head.contains(':'));
        if url.is_empty() || has_scheme || url.starts_with('#') || url.starts_with("//") {
            return url.to_owned();
        }
        if let Some(path) = from_root(folder, url) {
            format!("{base}{path}")
        } else {
            escaped = Some(url.to_owned());
            url.to_owned()
        }
    };
    let mut fence: Option<&str> = None;
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        let start = line.trim_start();
        let marker = ["```", "~~~"].into_iter().find(|m| start.starts_with(m));
        if let Some(open) = fence {
            out.push_str(line);
            if marker == Some(open) {
                fence = None;
            }
            continue;
        }
        if marker.is_some() {
            fence = marker;
            out.push_str(line);
            continue;
        }
        let new = images.replace_all(line, |found: &Captures<'_>| {
            if let Some(target) = found.name("target") {
                return format!("{}{}", &found["md"], absolute(target.as_str()));
            }
            let value = &found["value"];
            let value = if found["attr"].starts_with("srcset") {
                value
                    .split(',')
                    .map(|candidate| {
                        let mut words = candidate.split_whitespace();
                        let url = absolute(words.next().unwrap_or(""));
                        std::iter::once(url.as_str())
                            .chain(words)
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            } else {
                absolute(value)
            };
            format!("{}{q}{value}{q}", &found["attr"], q = &found["q"])
        });
        out.push_str(&new);
    }
    match escaped {
        Some(url) => Err(fail(format!("{url} leaves the repository"))),
        None => Ok(out),
    }
}

/// Arguments of `brandforge readme-logo`.
#[derive(Debug, clap::Args)]
pub struct ReadmeLogoArgs {
    /// The project directory (or the brand/ directory itself).
    directory: PathBuf,
    /// Change nothing; exit 1 when files are stale or a check fails.
    #[arg(long)]
    check: bool,
    /// Print for a package registry instead of writing: URLs point at this GitHub repository (owner/name).
    #[arg(long, requires = "tag", conflicts_with = "check")]
    repo: Option<String>,
    /// The release tag the printed URLs are pinned to.
    #[arg(long, requires = "repo")]
    tag: Option<String>,
    /// With --repo: the snippet with the animated logo.
    #[arg(long, requires = "repo", conflicts_with = "rewrite")]
    animated: bool,
    /// With --repo: print this Markdown file with its relative image URLs pinned, instead of the snippet.
    #[arg(long, requires = "repo")]
    rewrite: Option<PathBuf>,
}

fn pinned(args: &ReadmeLogoArgs, kit: &Path, set: &LogoSet) -> Result<String, LogoError> {
    let (Some(repo), Some(tag)) = (&args.repo, &args.tag) else {
        return Err(fail("--repo and --tag go together"));
    };
    let base = raw_base(repo, tag)?;
    let full = kit.canonicalize().map_err(fail)?;
    let root = full.parent().ok_or_else(|| fail("the kit has no parent"))?;
    if let Some(file) = &args.rewrite {
        let text =
            fs::read_to_string(file).map_err(|e| fail(format!("{}: {e}", file.display())))?;
        let file = file.canonicalize().map_err(fail)?;
        let folder = file
            .parent()
            .and_then(|dir| dir.strip_prefix(root).ok())
            .ok_or_else(|| fail("the file to rewrite is not in the kit's repository"))?;
        return rewrite(&text, &base, folder);
    }
    let wanted = if args.animated {
        SNIPPET_ANIMATED_FILE
    } else {
        SNIPPET_FILE
    };
    let snippet = set
        .files
        .iter()
        .find(|(path, _)| *path == wanted)
        .and_then(|(_, data)| std::str::from_utf8(data).ok())
        .ok_or_else(|| fail("no snippet"))?;
    rewrite(snippet, &base, Path::new(""))
}

/// Write the files that changed (or list them with `check`) and remove an outdated GIF.
fn apply(
    kit: &Path,
    set: &LogoSet,
    check: bool,
    out: &mut impl Write,
) -> io::Result<(usize, usize)> {
    let (mut changed, mut same) = (0, 0);
    for (rel, data) in &set.files {
        let path = kit.join(rel);
        if fs::read(&path).is_ok_and(|have| &have == data) {
            same += 1;
            continue;
        }
        changed += 1;
        if check {
            writeln!(out, "stale {rel}")?;
        } else {
            fs::create_dir_all(kit.join(DIR))?;
            fs::write(&path, data)?;
            writeln!(out, "wrote {rel}")?;
        }
    }
    if kit.join(GIF_FILE).is_file() && !set.files.iter().any(|(rel, _)| *rel == GIF_FILE) {
        changed += 1;
        if check {
            writeln!(out, "stale {GIF_FILE}")?;
        } else {
            fs::remove_file(kit.join(GIF_FILE))?;
            writeln!(out, "removed {GIF_FILE}")?;
        }
    }
    Ok((changed, same))
}

fn failed(message: &dyn std::fmt::Display, code: u8) -> io::Result<ExitCode> {
    writeln!(io::stderr(), "brandforge: {message}")?;
    Ok(ExitCode::from(code))
}

/// Run `brandforge readme-logo`: exit 2 when there is no kit or the arguments are unusable, 1 on a failed check or
/// (with `--check`) a stale file.
///
/// # Errors
///
/// When `out` or a file cannot be written.
pub fn run(args: &ReadmeLogoArgs, out: &mut impl Write) -> io::Result<ExitCode> {
    let kit = match find_kit(&args.directory) {
        Ok(kit) => kit,
        Err(error) => return failed(&error, 2),
    };
    let set = match load_brand(&kit)
        .map_err(fail)
        .and_then(|brand| plan(&kit, &brand))
    {
        Ok(set) => set,
        Err(error) => return failed(&error, 1),
    };
    for problem in &set.problems {
        writeln!(io::stderr(), "failed: {problem}")?;
    }
    let bad = !set.problems.is_empty();
    if args.repo.is_some() {
        if bad {
            return Ok(ExitCode::from(1));
        }
        return match pinned(args, &kit, &set) {
            Ok(text) => {
                out.write_all(text.as_bytes())?;
                Ok(ExitCode::SUCCESS)
            }
            Err(error) => failed(&error, 2),
        };
    }
    let (changed, same) = apply(&kit, &set, args.check, out)?;
    for note in &set.notes {
        writeln!(out, "note: {note}")?;
    }
    let verb = if args.check { "stale" } else { "written" };
    writeln!(
        out,
        "{changed} {verb}, {same} unchanged, {} failed check(s)",
        set.problems.len()
    )?;
    Ok(ExitCode::from(u8::from(bad || (args.check && changed > 0))))
}
