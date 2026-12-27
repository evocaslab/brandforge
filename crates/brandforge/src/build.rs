//! `brandforge build`: tokens, SVG variants, favicon, and PNG/ICO exports into `<kit>/generated/`.
//!
//! Port of `src/brandforge/build.py`. The build is a pure plan ([`plan`]) plus a writer ([`build`]) that touches only
//! files whose bytes changed, so a second run changes nothing; with `dry` it only lists what would change
//! (`build --check`). `tests/parity_build.rs` compares the plan's files with the Python reference's, and the PNG
//! files with the golden corpus. PNGs come from the `resvg` crate ([`crate::raster`]), so no binary is searched
//! for; `raster: false` skips PNG and ICO files as Python does when resvg is missing.
//!
//! Not part of this module: the brand book page (`generated/brand-book.html`, which `build` never deletes) and
//! `check`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write as _};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::animation;
use crate::assets::{RecordTheme, favicon_source, records_with};
use crate::banner::{self, Banners};
use crate::exporters;
use crate::extension;
use crate::fonts::locate;
use crate::legal::{REUSE_FILE, reuse_snippet};
use crate::lockup;
use crate::model::{Asset, Brand, Form, Profile, Replay, Theme};
use crate::motion;
use crate::raster;
use crate::svgtools::{
    compose_on_background, dark_recolour, normalise_hex, recolour, to_mono, with_dark_style,
};
use crate::terminal::{self, TERMINAL_FILE};
use crate::tokens::tokens_css;

pub const GENERATED_DIR: &str = "generated";
/// `brandforge book` output; `build` never deletes it.
pub const PREVIEW_FILE: &str = "brand-book.html";
/// The `<picture>` for an organisation's profile README (`profile: org` kits only).
pub const PROFILE_HEADER_FILE: &str = "generated/github/profile-header.md";
pub const ANIMATED_MARK_FILE: &str = "generated/mark-animated.svg";
const ANIMATED_BANNER_FILE: &str = "generated/banner-animated.svg";
const ANIMATED_BANNER_DARK_FILE: &str = "generated/banner-animated-dark.svg";
pub const CSS_FILE: &str = "generated/tokens.css";
pub const MANIFEST_FILE: &str = "generated/manifest.json";
/// The mark fills about 70 % of an opaque app icon (branding practice).
pub const ICON_SCALE: f64 = 0.7;
/// Python's `compose_on_background` default.
const COMPOSE_SIZE: u32 = 512;
/// The version the manifest records; the Python package's until cut-over.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// A master is missing or unreadable, an output is refused, or a PNG cannot be made.
#[derive(Debug)]
pub struct BuildError(pub String);

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for BuildError {}

fn fail(what: impl fmt::Display) -> BuildError {
    BuildError(what.to_string())
}

/// An OS error as Python's `strerror` words it: no `(os error N)` suffix.
fn io_text(error: &io::Error) -> String {
    let text = error.to_string();
    match text.rfind(" (os error") {
        Some(at) => text[..at].to_owned(),
        None => text,
    }
}

/// One PNG to render: where it goes (relative to the kit), the SVG and the size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RasterJob {
    pub path: String,
    pub svg: String,
    pub width: u32,
    pub height: u32,
}

/// ICO path to the PNG paths it embeds.
type IcoMap = IndexMap<String, Vec<String>>;

/// What `build` would write.
#[derive(Debug, Clone)]
pub struct Plan {
    /// Relative path to content, in write order.
    pub texts: IndexMap<String, String>,
    pub rasters: Vec<RasterJob>,
    /// ICO path to the PNG paths it embeds.
    pub ico: IndexMap<String, Vec<String>>,
}

/// What a build did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BuildReport {
    pub written: Vec<String>,
    pub unchanged: Vec<String>,
    pub removed: Vec<String>,
    pub stale: Vec<String>,
    pub png_skipped: Option<String>,
    /// Set when another brandforge version built the previous output.
    pub upgraded_from: Option<String>,
    /// After an upgrade: files the previous build did not make.
    pub new: Vec<String>,
}

/// (brandforge version, generated paths) of the previous build; `None` when there is no readable manifest. A manifest
/// without `version` was written by a brandforge that did not record it.
fn listed_files(manifest: &Path) -> Option<(String, BTreeSet<String>)> {
    let data: serde_json::Value = serde_json::from_str(&fs::read_to_string(manifest).ok()?).ok()?;
    let mut paths = BTreeSet::new();
    for part in ["files", "rasters"] {
        for entry in data.get(part)?.as_array()? {
            paths.insert(entry.get("path")?.as_str()?.to_owned());
        }
    }
    let version = match data.get("version") {
        Some(serde_json::Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
        None => "an earlier version".to_owned(),
    };
    Some((version, paths))
}

fn sha256_hex(data: &[u8]) -> String {
    let mut out = String::new();
    for byte in Sha256::digest(data) {
        // Writing to a `String` cannot fail.
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn replay_name(mode: Replay) -> &'static str {
    match mode {
        Replay::Hover => "hover",
        Replay::Focus => "focus",
    }
}

fn colour(brand: &Brand, token: &str, theme: Theme) -> String {
    normalise_hex(brand.roles.get(token).map_or(token, |role| match theme {
        Theme::Light => &role.light,
        Theme::Dark => &role.dark,
    }))
}

/// Light colour to dark colour: the role map (first role wins on a shared light value), then the brand's
/// `colour_map`, then the asset's own `colour_map`. Map keys and values are hex colours or role names.
#[must_use]
pub fn dark_mapping(brand: &Brand, asset: Option<&Asset>) -> BTreeMap<String, String> {
    let mut mapping = BTreeMap::new();
    for role in brand.roles.values() {
        mapping
            .entry(normalise_hex(&role.light))
            .or_insert_with(|| normalise_hex(&role.dark));
    }
    let tables = std::iter::once(&brand.colour_map).chain(asset.map(|asset| &asset.colour_map));
    for table in tables {
        for (light, dark) in table {
            mapping.insert(
                colour(brand, light, Theme::Light),
                colour(brand, dark, Theme::Dark),
            );
        }
    }
    mapping
}

/// The text of a master.
///
/// # Errors
///
/// The path leaves the kit and its family directories, or the file is missing or not UTF-8 text.
pub fn read_master(kit: &Path, brand: &Brand, rel: &str) -> Result<String, BuildError> {
    let unread = |error: io::Error| fail(format!("cannot read master {rel}: {}", io_text(&error)));
    let Some(path) = locate(kit, rel, &brand.family_dirs) else {
        // A file that is not there is reported as missing, inside the kit or not.
        fs::metadata(kit.join(rel)).map_err(unread)?;
        return Err(fail(format!("master {rel} leaves the kit directory")));
    };
    fs::read_to_string(path).map_err(unread)
}

/// The text of an asset's master: a generated one (`mark:`) from the brand, any other from its file.
///
/// # Errors
///
/// As [`read_master`].
pub fn asset_text(kit: &Path, brand: &Brand, asset: &Asset) -> Result<String, BuildError> {
    brand.made.get(&asset.path).map_or_else(
        || read_master(kit, brand, &asset.path),
        |text| Ok(text.clone()),
    )
}

/// The dark SVG of an asset: its own dark master when it lists one, else the light text remapped.
///
/// # Errors
///
/// The dark master cannot be read.
pub fn dark_version(
    kit: &Path,
    brand: &Brand,
    asset: &Asset,
    light_text: &str,
) -> Result<String, BuildError> {
    if let Some(dark_path) = &asset.dark_path {
        let master = read_master(kit, brand, dark_path)?;
        return Ok(recolour(
            &lockup::drawn(kit, brand, asset, &master),
            &BTreeMap::new(),
        ));
    }
    Ok(dark_recolour(light_text, &dark_mapping(brand, Some(asset))))
}

/// Asset id to animated SVG text, for the assets that declare an `animation`.
fn animated_masters(
    brand: &Brand,
    masters: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, BuildError> {
    let mut out = BTreeMap::new();
    for asset in &brand.assets {
        if let Some(spec) = &asset.animation {
            let master = masters.get(&asset.id).ok_or_else(|| fail("no master"))?;
            out.insert(
                asset.id.clone(),
                animation::render(master, spec).map_err(|error| fail(error.0))?,
            );
        }
    }
    Ok(out)
}

/// Ids of the lockup assets whose master text is drawn as paths into `generated/` (Python's `Asset.outlined`, set
/// while the brand loads).
#[must_use]
pub fn outlined_ids(kit: &Path, brand: &Brand) -> BTreeSet<String> {
    brand
        .assets
        .iter()
        .filter(|asset| {
            lockup::of_asset(kit, brand, asset)
                .iter()
                .any(|(rel, result)| *rel == asset.path && !lockup::has_text(&result.svg))
        })
        .map(|asset| asset.id.clone())
        .collect()
}

/// `texts` with the export formats' files (`tokens.json` and the `exports:` ones) after `tokens.css`. A path an
/// exporter shares with another output is an error.
fn with_exports(
    brand: &Brand,
    texts: IndexMap<String, String>,
    rasters: &[RasterJob],
    ico: &IndexMap<String, Vec<String>>,
) -> Result<IndexMap<String, String>, BuildError> {
    let exported = exporters::render_selected(brand);
    let mut clash: Vec<&str> = exported
        .keys()
        .copied()
        .filter(|path| {
            texts.contains_key(*path)
                || rasters.iter().any(|job| job.path == *path)
                || ico.contains_key(*path)
                || *path == MANIFEST_FILE
        })
        .collect();
    clash.sort_unstable();
    if !clash.is_empty() {
        return Err(fail(format!(
            "an export format writes a path another output writes: {}",
            clash.join(", ")
        )));
    }
    let mut out = IndexMap::new();
    if let Some(css) = texts.get(CSS_FILE) {
        out.insert(CSS_FILE.to_owned(), css.clone());
    }
    for (path, text) in exported {
        out.insert(path.to_owned(), text);
    }
    for (path, text) in texts {
        if path != CSS_FILE {
            out.insert(path, text);
        }
    }
    Ok(out)
}

fn first_of_form(brand: &Brand, form: Form) -> Option<&Asset> {
    brand.assets.iter().find(|asset| asset.form == form)
}

/// `favicon.svg` cut from the master `favicon_id`, for a kit that declares no favicon of its own and writes nothing
/// else there.
fn cut_favicon(
    brand: &Brand,
    masters: &BTreeMap<String, String>,
    favicon_id: Option<&str>,
    texts: &mut IndexMap<String, String>,
) -> Result<(), BuildError> {
    let file = format!("{GENERATED_DIR}/favicon.svg");
    let Some(id) = favicon_id else {
        return Ok(());
    };
    if first_of_form(brand, Form::Favicon).is_some() || texts.contains_key(&file) {
        return Ok(());
    }
    let master = masters.get(id).ok_or_else(|| fail("no master"))?;
    let asset = brand.assets.iter().find(|asset| asset.id == id);
    texts.insert(file, with_dark_style(master, &dark_mapping(brand, asset)));
    Ok(())
}

/// A declared asset may carry the name of a derived variant only while one of the two is not written.
fn claim(written: &mut BTreeSet<String>, id: &str) -> Result<(), BuildError> {
    if written.insert(id.to_owned()) {
        return Ok(());
    }
    Err(fail(format!(
        "two assets write `{id}`: rename the one that takes a variant's name"
    )))
}

/// Every file `build` writes, as text or as a PNG job.
///
/// # Errors
///
/// A master is missing or unusable, or an output is refused.
pub fn plan(kit: &Path, brand: &Brand) -> Result<Plan, BuildError> {
    let mut texts: IndexMap<String, String> = IndexMap::new();
    texts.insert(CSS_FILE.to_owned(), tokens_css(brand));
    if let Some(reuse) = reuse_snippet(brand) {
        texts.insert(REUSE_FILE.to_owned(), reuse);
    }
    let mut masters = BTreeMap::new();
    for asset in &brand.assets {
        let text = asset_text(kit, brand, asset)?;
        masters.insert(asset.id.clone(), lockup::drawn(kit, brand, asset, &text));
    }
    let animated = animated_masters(brand, &masters)?;
    if !animated.is_empty() {
        let replay: BTreeMap<String, Vec<String>> = brand
            .assets
            .iter()
            .filter_map(|asset| {
                asset.animation.as_ref().map(|spec| {
                    (
                        asset.id.clone(),
                        spec.replay
                            .iter()
                            .map(|mode| replay_name(*mode).to_owned())
                            .collect(),
                    )
                })
            })
            .collect();
        texts.insert(
            format!("{GENERATED_DIR}/{}", animation::LOADER_FILE),
            animation::loader(&replay),
        );
    }
    let outlined = outlined_ids(kit, brand);
    let asset_by_id = |id: &str| brand.assets.iter().find(|asset| asset.id == id);
    let mut written = BTreeSet::new();
    for record in records_with(brand, |asset| outlined.contains(&asset.id)) {
        // The favicon no asset declares is cut further down; a declared one, whatever its id, is written here.
        let cut_later = record.id == "favicon"
            && record.form == Form::Favicon
            && first_of_form(brand, Form::Favicon).is_none();
        if !record.generated || cut_later {
            continue;
        }
        claim(&mut written, &record.id)?;
        if let Some(text) = brand
            .made
            .get(&record.path)
            .or_else(|| animated.get(&record.id))
        {
            texts.insert(record.path.clone(), text.clone());
            continue;
        }
        if outlined.contains(&record.id) && asset_by_id(&record.id).is_some() {
            let text = masters.get(&record.id).ok_or_else(|| fail("no master"))?;
            texts.insert(record.path.clone(), text.clone());
            continue;
        }
        let base_id = record
            .id
            .rsplit_once('-')
            .map_or(record.id.as_str(), |(base, _)| base);
        let base_master = masters.get(base_id).ok_or_else(|| fail("no master"))?;
        let source = animated.get(base_id).unwrap_or(base_master);
        let text = if record.theme == RecordTheme::Dark {
            let owner = asset_by_id(base_id);
            match owner.filter(|owner| owner.dark_path.is_some()) {
                Some(owner) => {
                    let dark_path = owner.dark_path.as_deref().unwrap_or_default();
                    let dark_source =
                        lockup::drawn(kit, brand, owner, &read_master(kit, brand, dark_path)?);
                    let dark_source = match &owner.animation {
                        Some(spec) => {
                            animation::render(&dark_source, spec).map_err(|error| fail(error.0))?
                        }
                        None => dark_source,
                    };
                    recolour(&dark_source, &BTreeMap::new())
                }
                None => dark_recolour(source, &dark_mapping(brand, owner)),
            }
        } else {
            to_mono(&recolour(source, &BTreeMap::new()))
        };
        texts.insert(record.path.clone(), text);
    }
    let favicon_id = favicon_source(brand);
    cut_favicon(brand, &masters, favicon_id, &mut texts)?;

    let (mut rasters, ico) = raster_plan(brand, &masters, favicon_id)?;
    rasters.extend(extension_and_banners(kit, brand, &masters, &mut texts)?);
    texts.insert(TERMINAL_FILE.to_owned(), terminal::palette_json(brand));
    let texts = with_exports(brand, texts, &rasters, &ico)?;
    let texts = with_manifest(texts, &rasters, &ico)?;
    Ok(Plan {
        texts,
        rasters,
        ico,
    })
}

/// `texts` and the manifest that lists them (and the rasters), written last.
fn with_manifest(
    mut texts: IndexMap<String, String>,
    rasters: &[RasterJob],
    ico: &IndexMap<String, Vec<String>>,
) -> Result<IndexMap<String, String>, BuildError> {
    let mut sorted: Vec<(&String, &String)> = texts.iter().collect();
    sorted.sort();
    let files: Vec<serde_json::Value> = sorted
        .into_iter()
        .map(|(path, text)| {
            json!({"path": path, "bytes": text.len(), "sha256": sha256_hex(text.as_bytes())})
        })
        .collect();
    let mut listed: Vec<serde_json::Value> = rasters
        .iter()
        .map(|job| json!({"path": job.path, "width": job.width, "height": job.height}))
        .collect();
    listed.extend(
        ico.iter()
            .map(|(path, parts)| json!({"path": path, "embeds": parts})),
    );
    let manifest = json!({
        "generator": "brandforge",
        "version": VERSION,
        "files": files,
        "rasters": listed,
    });
    let text = serde_json::to_string_pretty(&manifest).map_err(fail)? + "\n";
    texts.insert(MANIFEST_FILE.to_owned(), text);
    Ok(texts)
}

/// Add the extension fragment and the banner texts to `texts`; return the extension icons and social cards.
fn extension_and_banners(
    kit: &Path,
    brand: &Brand,
    masters: &BTreeMap<String, String>,
    texts: &mut IndexMap<String, String>,
) -> Result<Vec<RasterJob>, BuildError> {
    let mut rasters: Vec<RasterJob> = extension::jobs(brand, masters)
        .map_err(fail)?
        .into_iter()
        .map(|job| RasterJob {
            path: job.path,
            svg: job.svg,
            width: job.size,
            height: job.size,
        })
        .collect();
    if let Some(fragment) = extension::fragment(brand) {
        texts.insert(extension::FRAGMENT_FILE.to_owned(), fragment);
    }
    if let Some(mut banners) = banners(kit, brand, masters)? {
        add_motion(kit, brand, masters, &mut banners, texts)?;
        if brand.profile == Profile::Org
            && let Some((_, header)) = banners
                .texts
                .iter()
                .find(|(path, _)| path == banner::HEADER_FILE)
        {
            texts.insert(PROFILE_HEADER_FILE.to_owned(), header.clone());
        }
        for (path, text) in banners.texts {
            texts.insert(path, text);
        }
        rasters.extend(banners.cards.into_iter().map(|card| RasterJob {
            path: card.path,
            svg: card.svg,
            width: card.width,
            height: card.height,
        }));
    }
    Ok(rasters)
}

/// `mark.motion`: the animated mark, the animated banners, and a README header that shows them. The still files stay.
fn add_motion(
    kit: &Path,
    brand: &Brand,
    masters: &BTreeMap<String, String>,
    stills: &mut Banners,
    texts: &mut IndexMap<String, String>,
) -> Result<(), BuildError> {
    let Some(motion) = brand.motion else {
        return Ok(());
    };
    let Some(mark) = first_of_form(brand, Form::Mark) else {
        return Ok(());
    };
    let master = masters.get(&mark.id).ok_or_else(|| fail("no master"))?;
    let animate = |svg: &str| motion::animate(svg, motion).map_err(fail);
    let light = animate(&recolour(master, &BTreeMap::new()))?;
    let dark = animate(&dark_version(kit, brand, mark, master)?)?;
    let (Some(light), Some(dark)) = (light, dark) else {
        return Ok(());
    };
    let moving = banner::render(kit, brand, Some(&light), Some(&dark)).map_err(fail)?;
    let renamed = [
        (banner::BANNER_FILE, ANIMATED_BANNER_FILE),
        (banner::BANNER_DARK_FILE, ANIMATED_BANNER_DARK_FILE),
    ];
    for (path, text) in moving.into_iter().flat_map(|moving| moving.texts) {
        if let Some((_, to)) = renamed.iter().find(|(from, _)| *from == path) {
            texts.insert((*to).to_owned(), text);
        }
    }
    for (path, text) in &mut stills.texts {
        if path == banner::HEADER_FILE {
            for (from, to) in renamed {
                *text = text.replace(from, to);
            }
        }
    }
    texts.insert(ANIMATED_MARK_FILE.to_owned(), light);
    Ok(())
}

/// The README banners and social cards from the first `mark` master (dark colours for the dark banner).
fn banners(
    kit: &Path,
    brand: &Brand,
    masters: &BTreeMap<String, String>,
) -> Result<Option<Banners>, BuildError> {
    let Some(mark) = first_of_form(brand, Form::Mark) else {
        return banner::render(kit, brand, None, None).map_err(fail);
    };
    let master = masters.get(&mark.id).ok_or_else(|| fail("no master"))?;
    let light = recolour(master, &BTreeMap::new());
    let dark = dark_version(kit, brand, mark, master)?;
    banner::render(kit, brand, Some(&light), Some(&dark)).map_err(fail)
}

fn raster_plan(
    brand: &Brand,
    masters: &BTreeMap<String, String>,
    favicon_id: Option<&str>,
) -> Result<(Vec<RasterJob>, IcoMap), BuildError> {
    let mut rasters = Vec::new();
    let mut ico = IndexMap::new();
    let background = brand
        .roles
        .get(&brand.icons.background_role)
        .map(|role| role.light.to_uppercase())
        .ok_or_else(|| fail(format!("no role {}", brand.icons.background_role)))?;
    let png = format!("{GENERATED_DIR}/png");
    let mut square = |source: &str,
                      path: String,
                      size: u32,
                      opaque: bool,
                      scale: f64|
     -> Result<(), BuildError> {
        let master = masters
            .get(source)
            .ok_or_else(|| fail(format!("no master {source}")))?;
        let svg = if opaque {
            compose_on_background(master, &background, scale, COMPOSE_SIZE).map_err(fail)?
        } else {
            master.clone()
        };
        rasters.push(RasterJob {
            path,
            svg,
            width: size,
            height: size,
        });
        Ok(())
    };
    if let Some(id) = favicon_id {
        for size in [16, 32, 48] {
            square(
                id,
                format!("{png}/favicon-{size}.png"),
                size,
                false,
                ICON_SCALE,
            )?;
        }
        ico.insert(
            format!("{GENERATED_DIR}/favicon.ico"),
            [16, 32, 48]
                .iter()
                .map(|size| format!("{png}/favicon-{size}.png"))
                .collect(),
        );
    }
    let mark = first_of_form(brand, Form::Mark).map(|asset| asset.id.as_str());
    // A chosen `icons.source` is an opaque master drawn as the icon: used as is, never composed on the background.
    let source = brand.icons.source.as_deref();
    if let Some(icon) = source.or(mark) {
        square(
            icon,
            format!("{png}/apple-touch-icon.png"),
            180,
            source.is_none(),
            ICON_SCALE,
        )?;
        square(icon, format!("{png}/icon-192.png"), 192, false, ICON_SCALE)?;
        square(icon, format!("{png}/icon-512.png"), 512, false, ICON_SCALE)?;
    }
    if let Some(maskable) = first_of_form(brand, Form::Maskable) {
        square(
            &maskable.id,
            format!("{png}/icon-maskable-512.png"),
            512,
            false,
            ICON_SCALE,
        )?;
    }
    let avatar = first_of_form(brand, Form::CircleSafe)
        .map(|asset| asset.id.as_str())
        .or(mark);
    if let Some(avatar) = avatar {
        for size in [400, 1024] {
            square(avatar, format!("{png}/avatar-{size}.png"), size, true, 1.0)?;
        }
    }
    Ok((rasters, ico))
}

/// Render one job.
///
/// # Errors
///
/// The SVG cannot be rendered.
pub fn render_png(job: &RasterJob) -> Result<Vec<u8>, BuildError> {
    raster::render_png(&job.svg, job.width, job.height)
        .map_err(|error| fail(format!("render failed for {}: {error}", job.path)))
}

fn write_if_changed(
    path: &Path,
    data: &[u8],
    report: &mut BuildReport,
    rel: &str,
    dry: bool,
) -> Result<(), BuildError> {
    if fs::read(path).is_ok_and(|have| have == data) {
        report.unchanged.push(rel.to_owned());
        return Ok(());
    }
    if dry {
        report.stale.push(rel.to_owned());
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| fail(format!("cannot write {rel}: {}", io_text(&error))))?;
    }
    crate::safe_write::write(path, data)
        .map_err(|error| fail(format!("cannot write {rel}: {}", io_text(&error))))?;
    report.written.push(rel.to_owned());
    Ok(())
}

/// Every file below `dir`, sorted as Python sorts `Path` objects (by path component).
fn files_below(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(next) = pending.pop() {
        let Ok(entries) = fs::read_dir(&next) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.is_file() {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

fn rel_of(kit: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(kit).ok()?;
    let parts: Vec<&str> = rel.iter().filter_map(|part| part.to_str()).collect();
    Some(parts.join("/"))
}

/// Write every generated file; with `dry`, only list the files that would change (`stale`). Without `raster`, PNG and
/// ICO files are skipped (and not reported).
///
/// # Errors
///
/// The plan fails, a PNG cannot be rendered, or a file cannot be written.
pub fn build(
    kit: &Path,
    brand: &Brand,
    dry: bool,
    raster: bool,
) -> Result<BuildReport, BuildError> {
    let mut report = BuildReport::default();
    let the_plan = plan(kit, brand)?;
    // Before the manifest is overwritten.
    let previous = listed_files(&kit.join(MANIFEST_FILE));
    for (rel, text) in &the_plan.texts {
        write_if_changed(&kit.join(rel), text.as_bytes(), &mut report, rel, dry)?;
    }
    let wanted: BTreeSet<String> = the_plan
        .texts
        .keys()
        .cloned()
        .chain(the_plan.rasters.iter().map(|job| job.path.clone()))
        .chain(the_plan.ico.keys().cloned())
        .collect();

    if raster {
        let mut pngs: BTreeMap<&str, Vec<u8>> = BTreeMap::new();
        for job in &the_plan.rasters {
            let data = render_png(job)?;
            write_if_changed(&kit.join(&job.path), &data, &mut report, &job.path, dry)?;
            pngs.insert(job.path.as_str(), data);
        }
        for (ico_path, parts) in &the_plan.ico {
            let images: Vec<&[u8]> = parts
                .iter()
                .map(|part| pngs.get(part.as_str()).map(Vec::as_slice))
                .collect::<Option<_>>()
                .ok_or_else(|| fail(format!("{ico_path} embeds a PNG that is not planned")))?;
            let data = raster::make_ico(&images).map_err(fail)?;
            write_if_changed(&kit.join(ico_path), &data, &mut report, ico_path, dry)?;
        }
    } else {
        report.png_skipped = Some("PNG and ICO files were not built".to_owned());
    }

    let root = kit.join(GENERATED_DIR);
    if root.is_dir() {
        for found in files_below(&root) {
            let Some(rel) = rel_of(kit, &found) else {
                continue;
            };
            let name = found.file_name().and_then(|name| name.to_str());
            if !wanted.contains(&rel) && name != Some(PREVIEW_FILE) {
                if dry {
                    report.stale.push(rel);
                } else {
                    fs::remove_file(&found).map_err(|error| {
                        fail(format!("cannot remove {rel}: {}", io_text(&error)))
                    })?;
                    report.removed.push(rel);
                }
            }
        }
    }
    if let Some((before_version, before)) = previous
        && before_version != VERSION
    {
        // Without rasters the PNG and ICO files are not there, so they are not reported.
        report.new = wanted
            .iter()
            .filter(|rel| !before.contains(*rel) && rel.as_str() != MANIFEST_FILE)
            .filter(|rel| dry || kit.join(rel).is_file())
            .cloned()
            .collect();
        report.upgraded_from = Some(before_version);
    }
    Ok(report)
}
