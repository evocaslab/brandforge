//! `brandforge dev ...` on the command line (`dev_app` in `src/brandforge/cli.py`): the output and exit codes of the
//! Python tool (0 ok, 1 the edit failed, 2 usage or no kit). The edits are in [`crate::devedit`].

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Subcommand};
use serde_json::{Map, Value};

use crate::devedit::{self, Comment, DevEditError, Source, Variant};
use crate::load::{find_kit, load_brand};
use crate::text::strip;

const EXIT_FINDINGS: u8 = 1;
const EXIT_USAGE: u8 = 2;

/// Edit the `development:` block of brand.yaml (the book's "Explorations" tab) in one command.
#[derive(Debug, Args)]
pub struct DevArgs {
    #[command(subcommand)]
    command: DevCommand,
}

#[derive(Debug, Subcommand)]
enum DevCommand {
    /// Add an item (a thing in development) with no variants and no comments yet.
    AddItem(AddItemArgs),
    /// Add a variant to an item: exactly one of --path, --colours, --text.
    AddVariant(AddVariantArgs),
    /// Add a comment to an item; prints the new comment's id.
    Comment(CommentArgs),
    /// Set an item's status; `chosen` needs --became <asset id> unless the item already has it.
    SetStatus(SetStatusArgs),
}

#[derive(Debug, Args)]
struct AddItemArgs {
    /// The project directory (or the brand/ directory itself).
    directory: PathBuf,
    /// The development item id.
    item_id: String,
    /// One of: name, mark, lockup, colour, type, image, animation, copy.
    #[arg(long)]
    kind: String,
    /// The title; the same text is used for every language.
    #[arg(long)]
    title: String,
    /// One of: idea, exploring, candidate, chosen, rejected.
    #[arg(long, default_value = "idea")]
    status: String,
}

#[derive(Debug, Args)]
struct AddVariantArgs {
    /// The project directory (or the brand/ directory itself).
    directory: PathBuf,
    /// The development item id.
    item_id: String,
    /// The new variant id (lower-case slug).
    variant_id: String,
    /// Short label.
    #[arg(long)]
    label: String,
    /// Who made it.
    #[arg(long)]
    author: String,
    /// An .svg, .png or .jpg in the kit (relative path).
    #[arg(long)]
    path: Option<String>,
    /// A colour set: name=#RRGGBB,name=#RRGGBB
    #[arg(long)]
    colours: Option<String>,
    /// A name or a line of copy.
    #[arg(long)]
    text: Option<String>,
    /// YYYY-MM-DD (default: today).
    #[arg(long = "date")]
    when: Option<String>,
    /// Mark it as the leading variant.
    #[arg(long)]
    pick: bool,
}

#[derive(Debug, Args)]
struct CommentArgs {
    /// The project directory (or the brand/ directory itself).
    directory: PathBuf,
    /// The development item id.
    item_id: String,
    /// Who writes it.
    #[arg(long)]
    author: String,
    /// Plain text, at most 2000 characters.
    #[arg(long)]
    text: String,
    /// The id of the comment this answers.
    #[arg(long)]
    reply_to: Option<String>,
    /// YYYY-MM-DD (default: today).
    #[arg(long = "date")]
    when: Option<String>,
}

#[derive(Debug, Args)]
struct SetStatusArgs {
    /// The project directory (or the brand/ directory itself).
    directory: PathBuf,
    /// The development item id.
    item_id: String,
    /// One of: idea, exploring, candidate, chosen, rejected.
    status: String,
    /// For `chosen`: the asset id it became.
    #[arg(long)]
    became: Option<String>,
}

fn fail(message: &dyn std::fmt::Display, code: u8) -> io::Result<ExitCode> {
    writeln!(io::stderr(), "brandforge: {message}")?;
    Ok(ExitCode::from(code))
}

/// Run one `dev` subcommand, writing its line to `out`.
///
/// # Errors
///
/// When `out` cannot be written.
pub fn run(args: &DevArgs, out: &mut impl Write) -> io::Result<ExitCode> {
    match &args.command {
        DevCommand::AddItem(a) => add_item(a, out),
        DevCommand::AddVariant(a) => add_variant(a, out),
        DevCommand::Comment(a) => comment(a, out),
        DevCommand::SetStatus(a) => set_status(a, out),
    }
}

/// The kit directory, or the usage failure the Python `_kit` makes.
fn kit_of(directory: &Path) -> Result<PathBuf, ExitCode> {
    find_kit(directory).map_err(|error| {
        // A failed write to stderr cannot be reported anywhere else.
        let _ = fail(&error, EXIT_USAGE);
        ExitCode::from(EXIT_USAGE)
    })
}

fn failed(error: &DevEditError) -> io::Result<ExitCode> {
    fail(error, EXIT_FINDINGS)
}

fn add_item(args: &AddItemArgs, out: &mut impl Write) -> io::Result<ExitCode> {
    let kit = match kit_of(&args.directory) {
        Ok(kit) => kit,
        Err(code) => return Ok(code),
    };
    let brand = match load_brand(&kit) {
        Ok(brand) => brand,
        Err(error) => return fail(&error, EXIT_FINDINGS),
    };
    let codes: Vec<String> = brand.languages.iter().map(|l| l.code.clone()).collect();
    if let Err(error) = devedit::add_item(
        &kit,
        &args.item_id,
        &args.kind,
        &args.title,
        &args.status,
        &codes,
    ) {
        return failed(&error);
    }
    writeln!(out, "added item {}", args.item_id)?;
    Ok(ExitCode::SUCCESS)
}

/// `--colours name=#RRGGBB,...` as a mapping; `None` when a part is not a pair.
fn colour_set(value: &str) -> Option<Value> {
    let mut set = Map::new();
    for part in value.split(',').filter(|p| !strip(p).is_empty()) {
        let (name, hex) = part.split_once('=')?;
        set.insert(strip(name).to_owned(), Value::String(strip(hex).to_owned()));
    }
    Some(Value::Object(set))
}

fn add_variant(args: &AddVariantArgs, out: &mut impl Write) -> io::Result<ExitCode> {
    let kit = match kit_of(&args.directory) {
        Ok(kit) => kit,
        Err(code) => return Ok(code),
    };
    let given: Vec<(&'static str, &String)> = [
        ("path", &args.path),
        ("colours", &args.colours),
        ("text", &args.text),
    ]
    .into_iter()
    .filter_map(|(key, value)| value.as_ref().map(|v| (key, v)))
    .collect();
    let [(key, value)] = given.as_slice() else {
        return fail(&"give exactly one of --path, --colours, --text", EXIT_USAGE);
    };
    let source = if *key == "colours" {
        match colour_set(value) {
            Some(set) => set,
            None => {
                return fail(
                    &"--colours wants name=#RRGGBB pairs separated by commas",
                    EXIT_USAGE,
                );
            }
        }
    } else {
        Value::String((*value).clone())
    };
    let variant = Variant {
        id: &args.variant_id,
        label: &args.label,
        author: &args.author,
        source: Source { key, value: source },
        when: args.when.as_deref(),
        pick: args.pick,
    };
    if let Err(error) = devedit::add_variant(&kit, &args.item_id, variant) {
        return failed(&error);
    }
    writeln!(out, "added variant {} to {}", args.variant_id, args.item_id)?;
    Ok(ExitCode::SUCCESS)
}

fn comment(args: &CommentArgs, out: &mut impl Write) -> io::Result<ExitCode> {
    let kit = match kit_of(&args.directory) {
        Ok(kit) => kit,
        Err(code) => return Ok(code),
    };
    let entry = Comment {
        author: &args.author,
        text: &args.text,
        reply_to: args.reply_to.as_deref(),
        when: args.when.as_deref(),
    };
    match devedit::add_comment(&kit, &args.item_id, &entry) {
        Ok(id) => {
            writeln!(out, "added comment {id} to {}", args.item_id)?;
            Ok(ExitCode::SUCCESS)
        }
        Err(error) => failed(&error),
    }
}

fn set_status(args: &SetStatusArgs, out: &mut impl Write) -> io::Result<ExitCode> {
    let kit = match kit_of(&args.directory) {
        Ok(kit) => kit,
        Err(code) => return Ok(code),
    };
    if let Err(error) =
        devedit::set_status(&kit, &args.item_id, &args.status, args.became.as_deref())
    {
        return failed(&error);
    }
    writeln!(out, "{} is now {}", args.item_id, args.status)?;
    Ok(ExitCode::SUCCESS)
}
