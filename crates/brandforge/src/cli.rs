//! The command line. The Python CLI (`src/brandforge/cli.py`) is the reference: same names, output and exit codes
//! (0 ok, 1 findings, 2 usage). Only the commands whose output matches it are listed here.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{ArgAction, Parser, Subcommand};
use serde::Serialize;

use crate::assets::{self, Request};
use crate::formats::{self, Format};
use crate::load::{ConfigError, find_kit, load_brand};
use crate::model::Theme;
use crate::text::json_string;

/// The version of every `--json` output shape, as its `schema_version` key.
const JSON_SCHEMA_VERSION: u32 = 1;
const EXIT_FINDINGS: u8 = 1;
const EXIT_USAGE: u8 = 2;

/// Check and build the brand files of an app from brand.yaml and its master SVGs.
#[derive(Debug, Parser)]
#[command(name = "brandforge", version, disable_version_flag = true)]
pub struct Cli {
    /// Show the version.
    #[arg(long, action = ArgAction::Version)]
    version: Option<bool>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// List the export formats: spec and version, always on or opt-in (`exports:` in brand.yaml), outputs.
    Formats {
        /// Print JSON.
        #[arg(long)]
        json: bool,
    },
    /// Print the asset file for a form, display size and theme (exit 1 when nothing fits).
    Resolve(ResolveArgs),
}

#[derive(Debug, clap::Args)]
struct ResolveArgs {
    /// Asset form, e.g. mark, still, animated.
    form: String,
    /// Display size in pixels.
    #[arg(value_parser = clap::value_parser!(u32).range(1..))]
    size: u32,
    /// light or dark.
    theme: String,
    /// Prefer still assets.
    #[arg(long)]
    reduced_motion: bool,
    /// The kit directory (or its parent).
    #[arg(long = "dir", default_value = ".")]
    directory: PathBuf,
    /// Print JSON.
    #[arg(long)]
    json: bool,
}

#[derive(Serialize)]
struct FormatsDocument<'a> {
    schema_version: u32,
    formats: &'a [Format],
}

/// Run the parsed command, writing its report to `out`.
///
/// # Errors
///
/// When `out` cannot be written.
pub fn run(cli: &Cli, out: &mut impl Write) -> io::Result<ExitCode> {
    match &cli.command {
        Command::Formats { json: true } => {
            let document = FormatsDocument {
                schema_version: JSON_SCHEMA_VERSION,
                formats: &formats::REGISTRY,
            };
            serde_json::to_writer_pretty(&mut *out, &document)?;
            writeln!(out)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Formats { json: false } => {
            write_formats(out)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Resolve(args) => run_resolve(args, out),
    }
}

fn run_resolve(args: &ResolveArgs, out: &mut impl Write) -> io::Result<ExitCode> {
    match find(args) {
        Err(error) => {
            writeln!(io::stderr(), "brandforge: {error}")?;
            Ok(ExitCode::from(EXIT_USAGE))
        }
        Ok(None) => {
            if args.json {
                writeln!(
                    out,
                    r#"{{"schema_version": {JSON_SCHEMA_VERSION}, "path": null}}"#
                )?;
            }
            Ok(ExitCode::from(EXIT_FINDINGS))
        }
        Ok(Some(found)) => {
            let path = found.path.display().to_string();
            if args.json {
                writeln!(
                    out,
                    r#"{{"schema_version": {JSON_SCHEMA_VERSION}, "path": {}, "form": {}, "id": {}}}"#,
                    json_string(&path),
                    json_string(&found.form),
                    json_string(&found.id)
                )?;
            } else {
                writeln!(out, "{path}")?;
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}

struct Found {
    path: PathBuf,
    form: String,
    id: String,
}

fn find(args: &ResolveArgs) -> Result<Option<Found>, ConfigError> {
    let kit = find_kit(&args.directory)?;
    let brand = load_brand(&kit)?;
    let Some(form) = assets::parse_form(&args.form) else {
        return Ok(None);
    };
    let theme = match args.theme.as_str() {
        "light" => Some(Theme::Light),
        "dark" => Some(Theme::Dark),
        _ => None,
    };
    let items = assets::records(&brand);
    let request = Request {
        form,
        size: args.size,
        theme,
        reduced_motion: args.reduced_motion,
    };
    Ok(
        assets::resolve(&items, request).map(|(record, matched)| Found {
            // `Path('.') / 'x'` is `x` in Python.
            path: if kit == Path::new(".") {
                PathBuf::from(&record.path)
            } else {
                kit.join(&record.path)
            },
            form: serde_json::to_value(matched)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default(),
            id: record.id.clone(),
        }),
    )
}

fn write_formats(out: &mut impl Write) -> io::Result<()> {
    for format in &formats::REGISTRY {
        let mode = if format.always_on {
            "always on"
        } else {
            "opt-in"
        };
        writeln!(
            out,
            "{}  {mode}  {} {}",
            format.name, format.spec, format.spec_version
        )?;
        writeln!(out, "  outputs: {}", format.outputs.join(", "))?;
        writeln!(out, "  {}", format.note)?;
        writeln!(out, "  {}", format.url)?;
    }
    let opt_in = formats::REGISTRY.iter().filter(|f| !f.always_on).count();
    writeln!(
        out,
        "{} format(s), {opt_in} opt-in (list them under `exports:` in brand.yaml)",
        formats::REGISTRY.len()
    )
}
