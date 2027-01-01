//! `init`, `init --from` and `migrate` against the Python reference.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use brandforge::bootstrap::bootstrap;
use brandforge::cli::{Cli, run};
use brandforge::load::parse_brand;
use brandforge::migrate::migrate;
use brandforge::scaffold::{SAMPLE, init_kit};
use clap::Parser;
use serde::Deserialize;

type Outcome = Result<(), Box<dyn Error>>;

#[derive(Deserialize)]
struct Vectors {
    cases: BTreeMap<String, Case>,
}

#[derive(Deserialize)]
struct Case {
    files: BTreeMap<String, String>,
    notes: Vec<String>,
    changed: BTreeMap<String, String>,
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scratch(name: &str) -> std::io::Result<PathBuf> {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if path.exists() {
        fs::remove_dir_all(&path)?;
    }
    fs::create_dir_all(&path)?;
    Ok(path)
}

fn count_files(folder: &Path) -> std::io::Result<usize> {
    let mut count = 0;
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        count += if path.is_dir() {
            count_files(&path)?
        } else {
            1
        };
    }
    Ok(count)
}

#[test]
fn init_writes_the_whole_template_once() -> Outcome {
    let templates = repo().join("crates/brandforge/assets/templates/init");
    assert_eq!(count_files(&templates)?, SAMPLE.len());
    let target = scratch("init")?;
    let written = init_kit(&target, false)?;
    assert_eq!(written.len(), SAMPLE.len());
    for (name, bytes) in SAMPLE {
        assert_eq!(fs::read(target.join("brand").join(name))?, bytes, "{name}");
    }
    let again = init_kit(&target, false).map_err(|error| error.to_string());
    assert_eq!(
        again.err(),
        Some(format!(
            "{} already exists (use --force to overwrite the sample files)",
            target.join("brand/brand.yaml").display()
        ))
    );
    assert!(init_kit(&target, true).is_ok());
    Ok(())
}

#[test]
fn init_from_guesses_what_python_guesses() -> Outcome {
    let text = fs::read_to_string(repo().join("tests/data/parity/bootstrap.json"))?;
    let vectors: Vectors = serde_json::from_str(&text)?;
    for (case, expected) in vectors.cases {
        let app = scratch(&format!("from-{case}"))?;
        for (name, content) in &expected.files {
            let path = app.join(name);
            fs::create_dir_all(path.parent().ok_or("a file has a parent")?)?;
            fs::write(path, content)?;
        }
        let guess = bootstrap(&app, &app, false)?;
        assert_eq!(guess.notes, expected.notes, "{case}");
        for (name, template) in SAMPLE {
            if name != "brand.yaml" && !name.starts_with("masters/") {
                continue;
            }
            let want = expected
                .changed
                .get(name)
                .map_or(template, |changed| changed.as_bytes());
            assert_eq!(
                fs::read(app.join("brand").join(name))?,
                want,
                "{case}: {name}"
            );
        }
    }
    Ok(())
}

#[test]
fn migrate_gives_the_model_of_the_python_result() -> Outcome {
    let data = repo().join("tests/data/migrate");
    let old = fs::read_to_string(data.join("schema-1.brand.yaml"))?;
    let expected = fs::read_to_string(data.join("schema-2.expected.brand.yaml"))?;
    let kit = scratch("migrate")?;
    let brand = kit.join("brand.yaml");
    fs::write(&brand, &old)?;

    let planned = migrate(&kit, true)?;
    assert!(!planned.written && !planned.already);
    assert!(planned.diff().contains("+schema: 2"));
    assert_eq!(fs::read_to_string(&brand)?, old);

    let done = migrate(&kit, false)?;
    assert!(done.written);
    assert_eq!(fs::read_to_string(&brand)?, done.new);
    let model = |text: &str| -> Result<serde_json::Value, Box<dyn Error>> {
        Ok(serde_json::to_value(parse_brand(text, None)?)?)
    };
    assert_eq!(model(&done.new)?, model(&expected)?);

    let again = migrate(&kit, false)?;
    assert!(again.already && !again.written);
    assert_eq!(again.diff(), "");
    Ok(())
}

#[test]
fn migrate_refuses_an_invalid_file() -> Outcome {
    let old = fs::read_to_string(repo().join("tests/data/migrate/schema-1.brand.yaml"))?;
    let broken = old.replacen("\"#0F766E\"", "\"#0F766\"", 1);
    let kit = scratch("migrate-invalid")?;
    fs::write(kit.join("brand.yaml"), &broken)?;
    let error = migrate(&kit, false).map_err(|error| error.0);
    assert!(error.is_err_and(|line| line.contains("fix it first")));
    assert_eq!(fs::read_to_string(kit.join("brand.yaml"))?, broken);
    Ok(())
}

#[test]
fn migrate_refuses_a_kit_with_extends() -> Outcome {
    let root = scratch("migrate-extends")?;
    fs::create_dir_all(root.join(".git"))?;
    let family = root.join("family");
    fs::create_dir_all(&family)?;
    let base = fs::read_to_string(repo().join("tests/data/migrate/schema-1.brand.yaml"))?;
    fs::write(family.join("brand.yaml"), &base)?;
    let kit = root.join("app/brand");
    fs::create_dir_all(&kit)?;
    let own = "schema: 1\nextends: ../../family/brand.yaml\nname: {en: Example App}\n";
    fs::write(kit.join("brand.yaml"), own)?;
    let err = match migrate(&kit, false) {
        Ok(done) => return Err(format!("expected refusal, got {done:?}").into()),
        Err(error) => error.0,
    };
    assert!(
        err.contains("a kit with `extends:` is not migrated"),
        "{err:?}"
    );
    assert_eq!(fs::read_to_string(kit.join("brand.yaml"))?, own);
    Ok(())
}

#[test]
fn the_commands_report_like_python() -> Outcome {
    let target = scratch("commands")?;
    let dir = target.to_string_lossy().into_owned();
    let mut out = Vec::new();
    let init = Cli::try_parse_from(["brandforge", "init", &dir])?;
    assert_eq!(run(&init, &mut out)?, ExitCode::SUCCESS);
    let text = String::from_utf8(out)?;
    assert!(text.starts_with(&format!("created {dir}/brand/book/voice.en.md\n")));
    assert!(text.ends_with(&format!(
        "`brandforge check {dir}` and `brandforge build {dir}`\n"
    )));

    let mut out = Vec::new();
    let migrate = ["brandforge", "migrate", &dir, "--dry-run", "--json"];
    let code = run(&Cli::try_parse_from(migrate)?, &mut out)?;
    assert_eq!(code, ExitCode::SUCCESS);
    let document: serde_json::Value = serde_json::from_slice(&out)?;
    assert_eq!(document["from"], 1);
    assert_eq!(document["written"], false);
    assert_eq!(document["dry_run"], true);
    Ok(())
}
