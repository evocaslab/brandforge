//! The command line. The Python CLI (`src/brandforge/cli.py`) is the reference: same names, output and exit codes
//! (0 ok, 1 findings, 2 usage). Only the commands whose output matches it are listed here.

use std::io::{self, Write};

use clap::{ArgAction, Parser, Subcommand};
use serde::Serialize;

use crate::formats::{self, Format};

/// The version of every `--json` output shape, as its `schema_version` key.
const JSON_SCHEMA_VERSION: u32 = 1;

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
pub fn run(cli: &Cli, out: &mut impl Write) -> io::Result<()> {
    match cli.command {
        Command::Formats { json: true } => {
            let document = FormatsDocument {
                schema_version: JSON_SCHEMA_VERSION,
                formats: &formats::REGISTRY,
            };
            serde_json::to_writer_pretty(&mut *out, &document)?;
            writeln!(out)
        }
        Command::Formats { json: false } => write_formats(out),
    }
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
