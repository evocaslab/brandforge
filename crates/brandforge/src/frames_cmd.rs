//! `brandforge frames`: writes one frame sheet per animated asset (port of `write_sheets` in `sheet.py`).
//!
//! The sheet page itself is [`crate::sheet::page`]; this module reads the masters and writes
//! `<out>/<asset id>.html`, only when the bytes change.

use std::fs;
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

use crate::build::read_master;
use crate::load::{find_kit, load_brand};
use crate::lockup;
use crate::model::Brand;
use crate::sheet;

/// Arguments of `brandforge frames`.
#[derive(Debug, clap::Args)]
pub struct FramesArgs {
    /// The project directory (or the brand/ directory itself).
    directory: PathBuf,
    /// Folder for the sheets, one <asset id>.html each.
    #[arg(long, default_value = "brandforge-frames")]
    out: PathBuf,
    /// Frames per sheet.
    #[arg(long, default_value_t = 12, value_parser = clap::value_parser!(u32).range(2..=60))]
    count: u32,
}

/// Run `brandforge frames`: exit 2 when there is no kit, 1 when the kit or a master cannot be used.
///
/// # Errors
///
/// When `out` cannot be written.
pub fn run(args: &FramesArgs, out: &mut impl Write) -> io::Result<ExitCode> {
    let kit = match find_kit(&args.directory) {
        Ok(kit) => kit,
        Err(error) => return fail(&error, 2),
    };
    let result = load_brand(&kit)
        .map_err(|error| error.to_string())
        .and_then(|brand| write_sheets(&kit, &brand, &args.out, args.count));
    match result {
        Ok(sheets) => {
            for path in &sheets.written {
                writeln!(out, "wrote {}", path.display())?;
            }
            writeln!(
                out,
                "{} written, {} unchanged",
                sheets.written.len(),
                sheets.unchanged.len()
            )?;
            Ok(ExitCode::SUCCESS)
        }
        Err(message) => fail(&message, 1),
    }
}

fn fail(message: &dyn std::fmt::Display, code: u8) -> io::Result<ExitCode> {
    writeln!(io::stderr(), "brandforge: {message}")?;
    Ok(ExitCode::from(code))
}

/// The sheets of one run: the files written and the ones already up to date.
#[derive(Debug, Default)]
pub struct Sheets {
    pub written: Vec<PathBuf>,
    pub unchanged: Vec<PathBuf>,
}

/// `path` as Python's `pathlib` spells it: no `.` components and no trailing slash.
fn py_path(path: &Path) -> PathBuf {
    let cleaned: PathBuf = path
        .components()
        .filter(|part| !matches!(part, Component::CurDir))
        .collect();
    if cleaned.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        cleaned
    }
}

/// Write `<out>/<asset id>.html` per declared animation.
///
/// # Errors
///
/// A master cannot be read, a frame cannot be made, or a sheet cannot be written (the message as printed).
pub fn write_sheets(kit: &Path, brand: &Brand, out: &Path, count: u32) -> Result<Sheets, String> {
    let out = py_path(out);
    let mut done = Sheets::default();
    for asset in &brand.assets {
        let Some(declared) = &asset.animation else {
            continue;
        };
        let text = read_master(kit, brand, &asset.path).map_err(|error| error.to_string())?;
        let master = lockup::drawn(kit, brand, asset, &text);
        let data = sheet::page(&asset.id, &master, declared, count)
            .map_err(|error| error.to_string())?
            .into_bytes();
        let target = out.join(format!("{}.html", asset.id));
        if fs::read(&target).is_ok_and(|current| current == data) {
            done.unchanged.push(target);
            continue;
        }
        fs::create_dir_all(&out).map_err(|error| format!("{}: {error}", out.display()))?;
        fs::write(&target, data).map_err(|error| format!("{}: {error}", target.display()))?;
        done.written.push(target);
    }
    Ok(done)
}
