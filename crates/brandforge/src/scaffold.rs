//! `brandforge init`: copy the sample kit (brand.yaml and master SVG slots) into `<dir>/brand/`.
//!
//! Port of `src/brandforge/scaffold.py`; the sample files are built into the binary.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use crate::light::Notice;
use crate::load::{BRAND_FILE, KIT_DIR, parse_brand};
use crate::sketch::Shape;

macro_rules! sample {
    ($($name:literal),* $(,)?) => {
        [$((
            $name,
            include_bytes!(concat!("../assets/templates/init/", $name)).as_slice(),
        )),*]
    };
}

/// The sample kit: path inside `brand/` and bytes, in the order `init` writes them.
pub const SAMPLE: [(&str, &[u8]); 13] = sample![
    "book/voice.en.md",
    "book/voice.uk.md",
    "brand.yaml",
    "fonts/inter-regular-subset.woff2",
    "fonts/inter-semibold-subset.woff2",
    "legal/OFL-Inter.txt",
    "legal/all-rights-reserved.txt",
    "masters/animated.svg",
    "masters/circle-safe.svg",
    "masters/mark.svg",
    "masters/maskable.svg",
    "masters/small-mark.svg",
    "masters/still.svg",
];

/// The sample kit's semibold font (Inter, OFL): the pinned font `dev sketch` draws its letters with.
pub const PINNED_FONT: &[u8] =
    include_bytes!("../assets/templates/init/fonts/inter-semibold-subset.woff2");

/// Why a kit could not be created.
#[derive(Debug)]
pub enum ScaffoldError {
    /// The target already holds a kit.
    Exists(PathBuf),
    /// A file or folder could not be read or written.
    Io(PathBuf, io::Error),
    /// An input file is not usable (a PNG that does not decode).
    Invalid(String),
}

impl fmt::Display for ScaffoldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Exists(path) => write!(
                f,
                "{} already exists (use --force to overwrite the sample files)",
                path.display()
            ),
            Self::Io(path, error) => write!(f, "{}: {error}", path.display()),
            Self::Invalid(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for ScaffoldError {}

/// `directory / name` as Python's `pathlib` writes it: no `.` parts.
#[must_use]
pub fn join(directory: &Path, name: &str) -> PathBuf {
    directory
        .components()
        .filter(|part| !matches!(part, Component::CurDir))
        .collect::<PathBuf>()
        .join(name)
}

pub(crate) fn write_file(path: &Path, bytes: &[u8]) -> Result<(), ScaffoldError> {
    let failed = |error| ScaffoldError::Io(path.to_path_buf(), error);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(failed)?;
    }
    crate::safe_write::write(path, bytes).map_err(failed)
}

fn free_kit(directory: &Path, force: bool) -> Result<PathBuf, ScaffoldError> {
    let kit = join(directory, KIT_DIR);
    if kit.join(BRAND_FILE).exists() && !force {
        return Err(ScaffoldError::Exists(kit.join(BRAND_FILE)));
    }
    Ok(kit)
}

/// What `init --light` puts into `brand.yaml`.
#[derive(Debug, Clone, Copy)]
pub struct LightInit<'a> {
    pub name: &'a str,
    pub tagline: &'a str,
    pub colour: &'a str,
    pub letters: Option<&'a str>,
    pub shape: Option<Shape>,
    pub profile: &'a str,
}

/// Write the one file of a light kit, `<directory>/brand/brand.yaml`; its mark is generated ([`crate::light`]).
/// Returns the file and what the kit will not get.
///
/// # Errors
///
/// [`ScaffoldError`] when a brand.yaml is there and `force` is off, the values do not make a kit (a colour that
/// fails its contrast names one that passes), or the file cannot be written.
pub fn init_light(
    directory: &Path,
    force: bool,
    values: &LightInit,
) -> Result<(PathBuf, Vec<Notice>), ScaffoldError> {
    let kit = free_kit(directory, force)?;
    // A JSON string is a YAML double-quoted one.
    let quoted = |text: &str| serde_json::Value::from(text).to_string();
    let mut text = format!(
        "# A light kit: `brandforge build` draws the mark from the name and the colour.\n\
         schema: 1\nprofile: {}\nname: {}\ntagline: {}\nmark:\n  colour: {}\n",
        values.profile,
        quoted(values.name),
        quoted(values.tagline),
        quoted(values.colour),
    );
    if let Some(letters) = values.letters {
        text = text + "  letters: " + &quoted(letters) + "\n";
    }
    if let Some(shape) = values.shape {
        text = text + "  shape: " + shape.name() + "\n";
    }
    let brand =
        parse_brand(&text, None).map_err(|error| ScaffoldError::Invalid(error.to_string()))?;
    let path = kit.join(BRAND_FILE);
    write_file(&path, text.as_bytes())?;
    Ok((path, brand.notices))
}

/// Create `<directory>/brand/` from the sample and return the files written.
///
/// # Errors
///
/// [`ScaffoldError`] when a brand.yaml is there and `force` is off, or a file cannot be written.
pub fn init_kit(directory: &Path, force: bool) -> Result<Vec<PathBuf>, ScaffoldError> {
    let kit = free_kit(directory, force)?;
    let mut written = Vec::with_capacity(SAMPLE.len());
    for (name, bytes) in SAMPLE {
        let path = kit.join(name);
        write_file(&path, bytes)?;
        written.push(path);
    }
    Ok(written)
}
