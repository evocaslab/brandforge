//! The command line. The Python CLI (`src/brandforge/cli.py`) is the reference: same names, output and exit codes
//! (0 ok, 1 findings, 2 usage). Only the commands whose output matches it are listed here.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{ArgAction, Parser, Subcommand};
use serde::Serialize;

use crate::assets::{self, Request};
use crate::bootstrap::bootstrap;
use crate::build;
use crate::check;
use crate::family::{self, FamilyInit};
use crate::formats::{self, Format};
use crate::from_image::from_image;
use crate::install;
use crate::light::Notice;
use crate::load::{ConfigError, find_kit, load_brand};
use crate::migrate::{Migration, migrate};
use crate::model::Theme;
use crate::options;
use crate::report;
use crate::scaffold::{LightInit, init_kit, init_light};
use crate::sketch::Shape;
use crate::text::json_string;
use crate::upgrade;

/// The version of every `--json` output shape, as its `schema_version` key.
const JSON_SCHEMA_VERSION: u32 = 1;
const EXIT_FINDINGS: u8 = 1;
const EXIT_USAGE: u8 = 2;

/// Check and build the brand files of an app from brand.yaml and its master SVGs.
#[derive(Debug, Parser)]
#[command(name = "brandforge", disable_version_flag = true)]
#[command(version = concat!(env!("CARGO_PKG_VERSION"), " (package ", env!("CARGO_PKG_NAME"), ")"))]
pub struct Cli {
    /// Show the version.
    #[arg(long, action = ArgAction::Version)]
    version: Option<bool>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Create brand/ with a sample brand.yaml and master SVG slots (or guessed from an app with --from).
    Init(InitArgs),
    /// Rewrite brand.yaml from schema 1 to the grouped schema 2 (pre-release). Exit 0 ok, 1 not migratable, 2 no kit.
    Migrate(MigrateArgs),
    /// Bring the vendored family file of a kit up to date, showing the diff.
    FamilyUpdate(FamilyUpdateArgs),
    /// Turn a light kit into a full one: the generated drawings become masters. Exit 0 ok, 1 not possible, 2 no kit.
    Upgrade(UpgradeArgs),
    /// List the export formats: spec and version, always on or opt-in (`exports:` in brand.yaml), outputs.
    Formats {
        /// Print JSON.
        #[arg(long)]
        json: bool,
    },
    /// Print the asset file for a form, display size and theme (exit 1 when nothing fits).
    Resolve(ResolveArgs),
    /// Write tokens, variants, favicon and PNG/ICO files into brand/generated.
    Build(BuildArgs),
    /// Validate brand.yaml, contrast, and every master SVG. Exit 0 ok, 1 errors (or warnings with --strict), 2 no kit.
    Check(CheckArgs),
    /// Write the brand book: one self-contained brand-book.html (no network) into brand/generated, or a fragment.
    #[command(alias = "preview")]
    Book(crate::book_cmd::BookArgs),
    /// Write one frame sheet per animation: frames at even times and the still frame, to review motion.
    Frames(crate::frames_cmd::FramesArgs),
    /// Write the README logo set (animated SVGs, 2x PNG, GIF, <picture> snippets) into brand/readme-logo, and check it.
    ReadmeLogo(crate::readme_logo::ReadmeLogoArgs),
    /// Print a plain-text page for AI agents: commands, flags, exit codes, the JSON shapes.
    AgentHelp,
    /// Read-only: which repos of the registry have a brand kit, and its status.
    Report(ReportArgs),
    /// Edit the `development:` block of brand.yaml (the book's "Explorations" tab) in one command.
    Dev(crate::dev_cmd::DevArgs),
}

#[derive(Debug, clap::Args)]
struct ReportArgs {
    /// An HQ registry directory, or one registry YAML file.
    registry: PathBuf,
    /// Where the clones live: <root>/<owner>/<repo> (default: repos/ of the HQ).
    #[arg(long)]
    repos_root: Option<PathBuf>,
    /// Print JSON instead of text.
    #[arg(long)]
    json: bool,
}

fn run_report(args: &ReportArgs, out: &mut impl Write) -> io::Result<ExitCode> {
    let items = match report::make_report(
        &args.registry,
        args.repos_root.as_deref(),
        &report::check_counts,
    ) {
        Ok(items) => items,
        Err(error) => return fail(&error, EXIT_USAGE),
    };
    if args.json {
        match report::to_json(&items, JSON_SCHEMA_VERSION) {
            Ok(text) => writeln!(out, "{text}")?,
            Err(error) => return fail(&error, EXIT_USAGE),
        }
    } else {
        writeln!(out, "{}", report::to_text(&items))?;
    }
    Ok(ExitCode::SUCCESS)
}

#[derive(Debug, clap::Args)]
struct CheckArgs {
    /// The project directory (or the brand/ directory itself).
    directory: PathBuf,
    /// Print JSON.
    #[arg(long)]
    json: bool,
    /// Treat warnings as errors.
    #[arg(long)]
    strict: bool,
}

#[derive(Debug, clap::Args)]
struct BuildArgs {
    /// The project directory (or the brand/ directory itself).
    directory: PathBuf,
    /// Change nothing; exit 1 when files are stale.
    #[arg(long)]
    check: bool,
    /// Also write the copies listed under `install:` in brand.yaml.
    #[arg(long, conflicts_with = "check")]
    install: bool,
}

#[derive(Debug, clap::Args)]
struct UpgradeArgs {
    /// The project directory (or the brand/ directory itself) of a light kit.
    directory: PathBuf,
    /// Show the diff and the new files; write nothing.
    #[arg(long)]
    dry_run: bool,
}

fn run_upgrade(args: &UpgradeArgs, out: &mut impl Write) -> io::Result<ExitCode> {
    let kit = match find_kit(&args.directory) {
        Ok(kit) => kit,
        Err(error) => return fail(&error, EXIT_USAGE),
    };
    let plan = match upgrade::plan(&kit) {
        Ok(plan) => plan,
        Err(error) => return fail(&error, EXIT_FINDINGS),
    };
    if args.dry_run {
        write!(out, "{}", plan.diff())?;
    } else if let Err(error) = upgrade::apply(&kit, &plan) {
        return fail(&error, EXIT_FINDINGS);
    }
    let verb = if args.dry_run {
        "would create"
    } else {
        "created"
    };
    if plan.moved {
        writeln!(
            out,
            "note: `mark.motion` ends here; the animated mark and banner are no longer built"
        )?;
    }
    for (path, _) in &plan.files {
        writeln!(out, "{verb} {}", path.display())?;
    }
    if args.dry_run {
        writeln!(out, "dry run: nothing written")?;
    } else {
        writeln!(
            out,
            "upgraded {}; comments were not carried over, see git. next: `brandforge build {}`",
            plan.brand_file.display(),
            shell_word(&args.directory)
        )?;
    }
    Ok(ExitCode::SUCCESS)
}

#[derive(Debug, clap::Args)]
struct FamilyUpdateArgs {
    /// The project directory (or the brand/ directory itself) of a kit with `extends:`.
    directory: PathBuf,
    /// The family brand file as it is now (in its own repo).
    #[arg(long)]
    from: PathBuf,
    /// Show the diff; write nothing.
    #[arg(long)]
    dry_run: bool,
}

fn run_family_update(args: &FamilyUpdateArgs, out: &mut impl Write) -> io::Result<ExitCode> {
    let kit = match find_kit(&args.directory) {
        Ok(kit) => kit,
        Err(error) => return fail(&error, EXIT_USAGE),
    };
    let changes = match family::plan_update(&kit, &args.from) {
        Ok(changes) => changes,
        Err(error) => return fail(&error, EXIT_USAGE),
    };
    let differing = changes.iter().filter(|change| !change.diff.is_empty());
    let count = differing.clone().count();
    for change in differing {
        write!(out, "{}", change.diff)?;
    }
    if count == 0 {
        writeln!(out, "the family files are current")?;
    } else if args.dry_run {
        writeln!(
            out,
            "dry run: {count} file(s) would change (nothing written)"
        )?;
    } else {
        match family::apply_update(&kit, &changes) {
            Ok(notices) => print_notices(&notices)?,
            Err(error) => return fail(&error, EXIT_FINDINGS),
        }
        writeln!(
            out,
            "updated {count} file(s); next: `brandforge build {}`",
            shell_word(&args.directory)
        )?;
    }
    Ok(ExitCode::SUCCESS)
}

#[derive(Debug, clap::Args)]
#[command(group(clap::ArgGroup::new("named").args(["light", "from_image"])))]
#[command(group(clap::ArgGroup::new("paint").args(["colour", "family", "preview"]).multiple(true)))]
struct InitArgs {
    /// The project directory (or the brand/ directory itself).
    directory: PathBuf,
    /// Overwrite an existing brand/ kit.
    #[arg(long)]
    force: bool,
    /// Bootstrap from the brand assets of an existing app (favicon, logo, manifest).
    #[arg(long = "from")]
    from: Option<PathBuf>,
    /// Start from a raster logo: its colours become roles with AA pairs; the masters are a draft (traced when
    /// vtracer or potrace is on PATH).
    #[arg(long = "from-image", conflicts_with = "from")]
    from_image: Option<PathBuf>,
    /// The brand name for `--light`, or for `--from-image` (default: from the file name).
    #[arg(long, requires = "named")]
    name: Option<String>,
    /// Write a light kit: one small brand.yaml, no drawings; `build` makes the mark from the name and the colour.
    #[arg(long, conflicts_with = "from", requires_all = ["name", "tagline", "paint"])]
    light: bool,
    /// The family brand file to inherit colours and the rest from, instead of `--colour` (`--light`).
    #[arg(long, requires = "light")]
    family: Option<PathBuf>,
    /// Write one page of colour and shape options instead of the kit (`--light`; `--colour` then optional).
    #[arg(long, requires = "light", conflicts_with = "family")]
    preview: bool,
    /// The tile of the mark (`--light`; default: from the name).
    #[arg(long, requires = "light", value_enum)]
    shape: Option<Shape>,
    /// What it does, in up to 8 words (`--light`).
    #[arg(long, requires = "light")]
    tagline: Option<String>,
    /// The brand colour, #RRGGBB (`--light`).
    #[arg(
        long,
        visible_alias = "color",
        requires = "light",
        conflicts_with = "family"
    )]
    colour: Option<String>,
    /// 1 to 3 letters of the mark (`--light`; default: from the name).
    #[arg(long, requires = "light")]
    letters: Option<String>,
    /// What the kit is for (`--light`).
    #[arg(long, requires = "light", default_value = "cli", value_parser = ["web", "cli", "library", "docs"])]
    profile: String,
}

/// What a light kit asked for and did not get, on stderr; the exit code stays.
fn print_notices(notices: &[Notice]) -> io::Result<()> {
    for notice in notices {
        writeln!(
            io::stderr(),
            "warning: {} ({})",
            notice.message,
            notice.code
        )?;
    }
    Ok(())
}

/// `init --light`.
fn run_init_light(args: &InitArgs, out: &mut impl Write) -> io::Result<ExitCode> {
    // clap requires the name, the tagline and a colour or a family with `--light`.
    let given = |value: &Option<String>| value.clone().unwrap_or_default();
    let (name, tagline, colour) = (given(&args.name), given(&args.tagline), given(&args.colour));
    if args.preview {
        let values = options::Options {
            name: &name,
            tagline: &tagline,
            colour: args.colour.as_deref(),
            letters: args.letters.as_deref(),
            shape: args.shape,
        };
        return match options::write(&args.directory, args.force, &values) {
            Ok(path) => {
                writeln!(out, "created {}; no kit was written", path.display())?;
                Ok(ExitCode::SUCCESS)
            }
            Err(error) => fail(&error, EXIT_USAGE),
        };
    }
    let done = match &args.family {
        Some(family) => family::init_family(
            &args.directory,
            args.force,
            &FamilyInit {
                name: &name,
                tagline: &tagline,
                letters: args.letters.as_deref(),
                shape: args.shape,
                profile: &args.profile,
                family,
            },
        ),
        None => init_light(
            &args.directory,
            args.force,
            &LightInit {
                name: &name,
                tagline: &tagline,
                colour: &colour,
                letters: args.letters.as_deref(),
                shape: args.shape,
                profile: &args.profile,
            },
        )
        .map(|(path, notices)| (vec![path], notices)),
    };
    let (paths, notices) = match done {
        Ok(done) => done,
        Err(error) => return fail(&error, EXIT_USAGE),
    };
    for path in paths {
        writeln!(out, "created {}", path.display())?;
    }
    print_notices(&notices)?;
    writeln!(
        out,
        "next: `brandforge build {}`, then paste brand/generated/readme-header.md at the top of the README",
        shell_word(&args.directory)
    )?;
    Ok(ExitCode::SUCCESS)
}

#[derive(Debug, clap::Args)]
struct MigrateArgs {
    /// The project directory (or the brand/ directory itself).
    directory: PathBuf,
    /// Show what would change; write nothing.
    #[arg(long)]
    dry_run: bool,
    /// Print the result as JSON.
    #[arg(long)]
    json: bool,
}

#[derive(Serialize)]
struct MigrateDocument<'a> {
    schema_version: u32,
    file: &'a str,
    from: u8,
    to: u8,
    already_schema_2: bool,
    dry_run: bool,
    written: bool,
    diff: String,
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
        Command::Init(args) => run_init(args, out),
        Command::Migrate(args) => run_migrate(args, out),
        Command::FamilyUpdate(args) => run_family_update(args, out),
        Command::Upgrade(args) => run_upgrade(args, out),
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
        Command::Build(args) => run_build(args, out),
        Command::Check(args) => run_check(args, out),
        Command::Book(args) => crate::book_cmd::run(args, out),
        Command::Frames(args) => crate::frames_cmd::run(args, out),
        Command::ReadmeLogo(args) => crate::readme_logo::run(args, out),
        Command::Report(args) => run_report(args, out),
        Command::Dev(args) => crate::dev_cmd::run(args, out),
        Command::AgentHelp => {
            write!(out, "{}", crate::agent_help::page(JSON_SCHEMA_VERSION))?;
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn run_check(args: &CheckArgs, out: &mut impl Write) -> io::Result<ExitCode> {
    let kit = match find_kit(&args.directory) {
        Ok(kit) => kit,
        Err(error) => return fail(&error, EXIT_USAGE),
    };
    let report = match check::run_check(&kit) {
        Ok(report) => report,
        Err(error) => return fail(&error, EXIT_FINDINGS),
    };
    if args.json {
        writeln!(out, "{}", report.to_json(args.strict))?;
    } else {
        out.write_all(report.to_text().as_bytes())?;
    }
    Ok(ExitCode::from(report.exit_code(args.strict)))
}

fn run_build(args: &BuildArgs, out: &mut impl Write) -> io::Result<ExitCode> {
    let kit = match find_kit(&args.directory) {
        Ok(kit) => kit,
        Err(error) => return fail(&error, EXIT_USAGE),
    };
    let result = load_brand(&kit)
        .map_err(|error| error.to_string())
        .and_then(|brand| {
            let report =
                build::build(&kit, &brand, args.check, true).map_err(|error| error.to_string())?;
            let copies = if args.check || args.install {
                install::install(&kit, &brand, args.check)?
            } else {
                install::Installed::default()
            };
            Ok((report, copies, brand.notices))
        });
    let (report, copies, notices) = match result {
        Ok(done) => done,
        Err(message) => return fail(&message, EXIT_FINDINGS),
    };
    print_notices(&notices)?;
    if args.check {
        for rel in &report.stale {
            writeln!(out, "stale {rel}")?;
        }
        for to in &copies.changed {
            writeln!(out, "stale copy {to}")?;
        }
        writeln!(
            out,
            "{} stale, {} up to date",
            report.stale.len(),
            report.unchanged.len()
        )?;
    } else {
        for rel in &report.written {
            writeln!(out, "wrote {rel}")?;
        }
        for rel in &report.removed {
            writeln!(out, "removed {rel}")?;
        }
        writeln!(
            out,
            "{} written, {} unchanged, {} removed",
            report.written.len(),
            report.unchanged.len(),
            report.removed.len()
        )?;
        for to in &copies.changed {
            writeln!(out, "installed {to}")?;
        }
    }
    if let Some(before) = &report.upgraded_from {
        writeln!(
            out,
            "upgraded: the previous output is from brandforge {before}, this is {}; {} new generated file(s)",
            build::VERSION,
            report.new.len()
        )?;
        for rel in &report.new {
            writeln!(out, "new {rel}")?;
        }
    }
    if let Some(note) = &report.png_skipped {
        writeln!(io::stderr(), "note: {note}")?;
    }
    let stale = args.check && !(report.stale.is_empty() && copies.changed.is_empty());
    Ok(ExitCode::from(if stale { EXIT_FINDINGS } else { 0 }))
}

fn fail(message: &dyn std::fmt::Display, code: u8) -> io::Result<ExitCode> {
    writeln!(io::stderr(), "brandforge: {message}")?;
    Ok(ExitCode::from(code))
}

/// A path as one shell word, so that a printed command can be pasted.
fn shell_word(path: &Path) -> String {
    let text = path.display().to_string();
    let plain = |c: char| c.is_alphanumeric() || "._-/".contains(c);
    if text.chars().all(plain) {
        text
    } else {
        format!("'{}'", text.replace('\'', r"'\''"))
    }
}

fn run_init(args: &InitArgs, out: &mut impl Write) -> io::Result<ExitCode> {
    if args.light {
        return run_init_light(args, out);
    }
    let result = match (&args.from, &args.from_image) {
        (Some(source), _) => bootstrap(source, &args.directory, args.force)
            .map(|guess| (guess.written, Some(guess.notes))),
        (None, Some(image)) => from_image(image, &args.directory, args.force, args.name.as_deref())
            .map(|guess| (guess.written, Some(guess.notes))),
        (None, None) => init_kit(&args.directory, args.force).map(|written| (written, None)),
    };
    let (written, notes) = match result {
        Ok(done) => done,
        Err(error) => return fail(&error, EXIT_USAGE),
    };
    for path in written {
        writeln!(out, "created {}", path.display())?;
    }
    if let Some(notes) = notes {
        writeln!(out, "guessed:")?;
        for note in notes {
            writeln!(out, "  {note}")?;
        }
    }
    let dir = shell_word(&args.directory);
    writeln!(
        out,
        "next: edit brand/brand.yaml and the SVGs in brand/masters, then `brandforge check {dir}` and `brandforge build {dir}`"
    )?;
    Ok(ExitCode::SUCCESS)
}

fn run_migrate(args: &MigrateArgs, out: &mut impl Write) -> io::Result<ExitCode> {
    let kit = match find_kit(&args.directory) {
        Ok(kit) => kit,
        Err(error) => return fail(&error, EXIT_USAGE),
    };
    let result = match migrate(&kit, args.dry_run) {
        Ok(result) => result,
        Err(error) => return fail(&error, EXIT_FINDINGS),
    };
    if args.json {
        write_migration_json(args, &result, out)?;
        return Ok(ExitCode::SUCCESS);
    }
    let path = result.path.display();
    if result.already {
        writeln!(out, "{path} is already schema 2; nothing to do")?;
    } else if args.dry_run {
        writeln!(out, "{}", result.diff())?;
        writeln!(
            out,
            "dry run: {path} would become schema 2 (nothing written)"
        )?;
    } else {
        writeln!(
            out,
            "migrated {path} to schema 2 (pre-release); comments were not carried over, see git"
        )?;
    }
    Ok(ExitCode::SUCCESS)
}

fn write_migration_json(
    args: &MigrateArgs,
    result: &Migration,
    out: &mut impl Write,
) -> io::Result<()> {
    let document = MigrateDocument {
        schema_version: JSON_SCHEMA_VERSION,
        file: &result.path.to_string_lossy(),
        from: if result.already { 2 } else { 1 },
        to: 2,
        already_schema_2: result.already,
        dry_run: args.dry_run,
        written: result.written,
        diff: result.diff(),
    };
    serde_json::to_writer_pretty(&mut *out, &document)?;
    writeln!(out)
}

fn run_resolve(args: &ResolveArgs, out: &mut impl Write) -> io::Result<ExitCode> {
    match find(args) {
        Err(error) => fail(&error, EXIT_USAGE),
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
            let path = found.path;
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
    path: String,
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
    // As `build` sees it: an outlined lockup is the file in `generated/`.
    let outlined = build::outlined_ids(&kit, &brand);
    let items = assets::records_with(&brand, |asset| outlined.contains(&asset.id));
    let request = Request {
        form,
        size: args.size,
        theme,
        reduced_motion: args.reduced_motion,
    };
    // The path is relative to the kit directory, as the Python tool prints it.
    Ok(
        assets::resolve(&items, request).map(|(record, matched)| Found {
            path: record.path.clone(),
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
