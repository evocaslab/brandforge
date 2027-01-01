//! `brandforge upgrade`: turn a light kit (`mark:`) into a full one. The generated drawings become masters, and what
//! `mark:` filled in is written into `brand.yaml`, so the kit looks as before and every part of it can be edited.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use similar::TextDiff;
use unicode_normalization::UnicodeNormalization;

use crate::inherit::{Document, EXTENDS_KEY};
use crate::light;
use crate::load::{BRAND_FILE, document, extend, load_brand};
use crate::model::{Asset, Brand};
use crate::pyyaml::safe_dump;
use crate::scaffold::{SAMPLE, join, write_file};

const FONT_FILE: &str = "fonts/inter-semibold-subset.woff2";
const FONT_LICENCE: &str = "legal/OFL-Inter.txt";
const HEADER: &str = "# Upgraded by `brandforge upgrade` from a light kit: the masters are the drawings `mark:` \
                      made.\n";

/// What an upgrade writes.
#[derive(Debug, Clone)]
pub struct Upgrade {
    pub brand_file: PathBuf,
    pub old: String,
    pub new: String,
    /// New files of the kit: masters, and the font the banner was drawn with.
    pub files: Vec<(PathBuf, Vec<u8>)>,
    /// The light kit's mark was animated; the full kit's is not.
    pub moved: bool,
}

impl Upgrade {
    /// The unified diff of `brand.yaml`.
    #[must_use]
    pub fn diff(&self) -> String {
        let path = self.brand_file.display();
        TextDiff::from_lines(&self.old, &self.new)
            .unified_diff()
            .header(&format!("{path} (light)"), &format!("{path} (full)"))
            .to_string()
    }
}

fn entry(asset: &Asset, path: &str) -> Result<Value, String> {
    let mut entry = json!({
        "id": asset.id,
        "form": serde_json::to_value(asset.form).map_err(|error| error.to_string())?,
        "path": path,
        "dark": asset.dark,
        "colour_map": asset.colour_map,
        "accept_dark_look": asset.accept_dark_look,
    });
    if let Some(map) = entry.as_object_mut() {
        if let Some(mono) = asset.mono {
            map.insert("mono".to_owned(), Value::from(mono));
        }
        if let Some(max_bytes) = asset.max_bytes {
            map.insert("max_bytes".to_owned(), Value::from(max_bytes));
        }
    }
    Ok(entry)
}

/// The merged document of `own`, with its family when it extends one.
fn merged(own: Document, source: &Path) -> Result<Document, String> {
    extend(own, Some(source))
        .map(|resolved| resolved.document)
        .map_err(|error| error.to_string())
}

/// The keys of the kit's own file, without `mark:`, plus what `mark:` filled in.
fn filled(own: &Document, source: &Path) -> Result<Document, String> {
    let whole = merged(own.clone(), source)?;
    let mut out = own.clone();
    out.shift_remove(light::KEY);
    let mut base = merged(out.clone(), source)?;
    if base.contains_key(light::KEY) {
        // The family has a `mark:` of its own: `null` unsets it in this kit.
        out.insert(light::KEY.to_owned(), Value::Null);
        base.shift_remove(light::KEY);
    }
    let mut expanded = whole;
    light::expand(&mut expanded)?;
    for (key, value) in &expanded {
        if base.get(key) != Some(value) {
            out.insert(key.clone(), value.clone());
        }
    }
    // A list replaces the family's, so it has to be whole.
    if (!out.contains_key("assets") || own.contains_key(EXTENDS_KEY))
        && let Some(assets) = expanded.get("assets")
    {
        out.insert("assets".to_owned(), assets.clone());
    }
    for key in ["name", "tagline"] {
        if let Some(texts) = out.get_mut(key).and_then(Value::as_object_mut) {
            for text in texts.values_mut() {
                if let Some(composed) = text.as_str().map(|text| text.nfc().collect::<String>()) {
                    *text = Value::from(composed);
                }
            }
        }
    }
    Ok(out)
}

fn template(name: &str) -> Result<&'static [u8], String> {
    SAMPLE
        .iter()
        .find(|(sample, _)| *sample == name)
        .map(|(_, bytes)| *bytes)
        .ok_or_else(|| format!("the binary has no {name}"))
}

/// The built-in font as files of the kit, so the banner keeps its letters.
fn add_font(
    brand: &Brand,
    kit: &Path,
    out: &mut Document,
    files: &mut Vec<(PathBuf, Vec<u8>)>,
) -> Result<(), String> {
    if !brand.fonts.is_empty() {
        return Ok(());
    }
    let mut fonts = Map::new();
    fonts.insert(
        "sans".to_owned(),
        json!({
            "family": "Inter",
            "fallback": ["system-ui", "Segoe UI", "Roboto", "Helvetica Neue", "Arial", "sans-serif"],
            "license": "OFL-1.1",
            "license_file": FONT_LICENCE,
            "files": [{"path": FONT_FILE, "weight": 600}],
        }),
    );
    out.insert("fonts".to_owned(), Value::Object(fonts));
    for name in [FONT_FILE, FONT_LICENCE] {
        files.push((join(kit, name), template(name)?.to_vec()));
    }
    Ok(())
}

/// What upgrading the kit would write. Writes nothing.
///
/// # Errors
///
/// The kit does not load, has no generated mark, or a file that is not this drawing stands where a master would go.
pub fn plan(kit: &Path) -> Result<Upgrade, String> {
    let brand_file = kit.join(BRAND_FILE);
    let old = fs::read_to_string(&brand_file)
        .map_err(|error| format!("{}: {error}", brand_file.display()))?;
    let brand = load_brand(kit).map_err(|error| error.to_string())?;
    if brand.tile.is_none() {
        return Err(format!(
            "{}: no generated mark to upgrade (only a kit whose `mark:` draws it is light)",
            brand_file.display()
        ));
    }
    let own = document(&old, "").map_err(|error| error.to_string())?;
    let mut out = filled(&own, &brand_file)?;

    let mut files = Vec::new();
    let mut assets = out
        .get("assets")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for asset in &brand.assets {
        let Some(drawing) = brand.made.get(&asset.path) else {
            continue;
        };
        let rel = format!("masters/{}.svg", asset.id);
        let target = join(kit, &rel);
        if fs::read(&target).is_ok_and(|have| have != drawing.as_bytes()) {
            return Err(format!(
                "{}: a different file is there; move it away first",
                target.display()
            ));
        }
        assets.push(entry(asset, &rel)?);
        files.push((target, drawing.clone().into_bytes()));
    }
    out.insert("assets".to_owned(), Value::Array(assets));
    add_font(&brand, kit, &mut out, &mut files)?;

    let new = format!("{HEADER}{}", safe_dump(&Value::Object(out)));
    Ok(Upgrade {
        brand_file,
        old,
        new,
        files,
        moved: brand.motion.is_some(),
    })
}

/// Write the upgrade and load the kit; a kit that no longer loads gets its old files back.
///
/// # Errors
///
/// A file cannot be written, or the result is not a valid kit.
pub fn apply(kit: &Path, upgrade: &Upgrade) -> Result<(), String> {
    let mut made: Vec<&Path> = Vec::new();
    let result = upgrade
        .files
        .iter()
        .try_for_each(|(path, bytes)| {
            if !path.exists() {
                made.push(path);
            }
            write_file(path, bytes).map_err(|error| error.to_string())
        })
        .and_then(|()| {
            write_file(&upgrade.brand_file, upgrade.new.as_bytes())
                .map_err(|error| error.to_string())
        })
        .and_then(|()| load_brand(kit).map_err(|error| error.to_string()));
    match result {
        Ok(_) => Ok(()),
        Err(error) => {
            for path in made {
                let _ = fs::remove_file(path);
            }
            let _ = crate::safe_write::write(&upgrade.brand_file, &upgrade.old);
            Err(error)
        }
    }
}
