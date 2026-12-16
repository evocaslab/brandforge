//! `brandforge book` (hidden alias `preview`): the brand book as one offline page, a fragment or a folio pair.
//!
//! Port of `book_command` and `_book_folio` in `cli.py`. Exit 0 ok, 1 when the kit or a master cannot be used,
//! 2 when there is no kit or an argument is unusable. Files are written only when their bytes change.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::build::{BuildError, GENERATED_DIR, PREVIEW_FILE};
use crate::folio::{render_folio, write_folio};
use crate::fonts::{embedded_size, size_text};
use crate::load::{find_kit, load_brand};
use crate::preview::{RenderError, render_fragment, render_preview};

const EXIT_FINDINGS: u8 = 1;
const EXIT_USAGE: u8 = 2;

/// Arguments of `brandforge book`.
#[derive(Debug, clap::Args)]
pub struct BookArgs {
    /// The project directory (or the brand/ directory itself).
    directory: PathBuf,
    /// Write an embeddable <section class=bk-book> fragment (scoped CSS, no script) to this file.
    #[arg(long)]
    fragment: Option<PathBuf>,
    /// Write the standalone page here instead of brand/generated/brand-book.html.
    #[arg(long)]
    out: Option<PathBuf>,
    /// Host attribute that carries the language (fragment).
    #[arg(long, default_value = "lang")]
    lang_attr: String,
    /// Host attribute that carries light or dark (fragment).
    #[arg(long, default_value = "data-theme")]
    theme_attr: String,
    /// Write a folio fragment pair (<id>.fragment.html/.json, <id>.tokens.css) into this page folder.
    #[arg(long)]
    folio: Option<PathBuf>,
    /// Fragment id and id prefix (folio).
    #[arg(long = "id", default_value = "brand")]
    frag_id: String,
}

fn fail(message: &dyn std::fmt::Display, code: u8) -> io::Result<ExitCode> {
    writeln!(io::stderr(), "brandforge: {message}")?;
    Ok(ExitCode::from(code))
}

fn render_failure(error: &RenderError) -> io::Result<ExitCode> {
    match error {
        RenderError::Usage(message) => fail(message, EXIT_USAGE),
        RenderError::Build(inner) => fail(inner, EXIT_FINDINGS),
    }
}

/// Write `text` to `path` when it differs, creating the parent folders.
fn write_if_changed(path: &Path, text: &str) -> io::Result<()> {
    if path.is_file() && fs::read(path)? == text.as_bytes() {
        return Ok(());
    }
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, text)
}

/// Run `brandforge book`.
///
/// # Errors
///
/// When the output cannot be written.
pub fn run(args: &BookArgs, out: &mut impl Write) -> io::Result<ExitCode> {
    let kit = match find_kit(&args.directory) {
        Ok(kit) => kit,
        Err(error) => return fail(&error, EXIT_USAGE),
    };
    let brand = match load_brand(&kit) {
        Ok(brand) => brand,
        Err(error) => return fail(&error, EXIT_FINDINGS),
    };
    if let Some(folio_dir) = &args.folio {
        return run_folio(&kit, &brand, folio_dir, &args.frag_id, out);
    }
    if let Some(fragment) = &args.fragment {
        let html = match render_fragment(&kit, &brand, &args.lang_attr, &args.theme_attr) {
            Ok(html) => html,
            Err(error) => return render_failure(&error),
        };
        write_if_changed(fragment, &html)?;
        writeln!(out, "wrote {}", fragment.display())?;
        return Ok(ExitCode::SUCCESS);
    }
    let html = match render_preview(&kit, &brand) {
        Ok(html) => html,
        Err(error) => return render_failure(&RenderError::Build(BuildError(error.0))),
    };
    let target = args
        .out
        .clone()
        .unwrap_or_else(|| kit.join(GENERATED_DIR).join(PREVIEW_FILE));
    write_if_changed(&target, &html)?;
    let (count, size) = embedded_size(&kit, &brand);
    let note = if count > 0 {
        format!(" (fonts embedded as base64: {})", size_text(count, size))
    } else {
        String::new()
    };
    writeln!(out, "wrote {}{note}", target.display())?;
    Ok(ExitCode::SUCCESS)
}

fn run_folio(
    kit: &Path,
    brand: &crate::model::Brand,
    folio_dir: &Path,
    frag_id: &str,
    out: &mut impl Write,
) -> io::Result<ExitCode> {
    let result = match render_folio(kit, brand, folio_dir, frag_id) {
        Ok(result) => result,
        Err(error) => return render_failure(&error),
    };
    let written = write_folio(&result, folio_dir)?;
    for rel in &written {
        writeln!(out, "wrote {}", folio_dir.join(rel).display())?;
    }
    writeln!(
        out,
        "{} written, {} unchanged",
        written.len(),
        result.files.len() - written.len()
    )?;
    for note in &result.notes {
        writeln!(io::stderr(), "note: {note}")?;
    }
    Ok(ExitCode::SUCCESS)
}
