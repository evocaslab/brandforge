//! `dev add-item | add-variant | comment | set-status` against the Python tool (vectors: `tests/dev_cases.py`).
//!
//! Each scenario replays the Python steps on a copy of the golden kit: exit code, both output streams and the whole
//! brand.yaml after every step must be the same bytes. The one allowed difference: a JSON Schema failure words the
//! problem as the `jsonschema` crate does (the loader's known gap), so those steps compare the place, the exit code and
//! that nothing was written.

#![allow(clippy::unwrap_used, reason = "test file")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

const VECTORS: &str = include_str!("../../../tests/data/parity/dev.json");

#[derive(Deserialize)]
struct Step {
    args: Vec<String>,
    exit_code: i32,
    stdout: String,
    stderr: String,
    brand: String,
}

#[derive(Deserialize)]
struct Scenario {
    name: String,
    start: String,
    steps: Vec<Step>,
}

fn golden() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/sample-kit")
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// The part of a message before the wording of a schema failure.
fn place(message: &str) -> &str {
    message.split_once(": ").map_or(message, |(head, _)| head)
}

#[test]
fn dev_commands_match_python() {
    let scenarios: Vec<Scenario> = serde_json::from_str(VECTORS).unwrap();
    assert!(!scenarios.is_empty());
    for scenario in scenarios {
        let root = std::env::temp_dir().join(format!(
            "brandforge-dev-{}-{}",
            scenario.name,
            std::process::id()
        ));
        let kit = root.join("kit");
        copy_dir(&golden(), &kit);
        fs::write(kit.join("brand.yaml"), &scenario.start).unwrap();
        let kit_text = kit.to_str().unwrap();
        for step in &scenario.steps {
            let mut args = vec!["dev".to_owned()];
            args.extend(step.args.iter().map(|a| a.replace("<KIT>", kit_text)));
            let output = Command::new(env!("CARGO_BIN_EXE_brandforge"))
                .args(&args)
                .output()
                .unwrap();
            let what = format!("{}: {:?}", scenario.name, step.args);
            assert_eq!(output.status.code(), Some(step.exit_code), "{what}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            let stderr = String::from_utf8(output.stderr)
                .unwrap()
                .replace(kit_text, "<KIT>");
            assert_eq!(stdout, step.stdout, "{what}");
            if step.stderr.contains("(schema ") {
                assert_eq!(place(&stderr), place(&step.stderr), "{what}");
            } else {
                assert_eq!(stderr, step.stderr, "{what}");
            }
            let brand = fs::read_to_string(kit.join("brand.yaml")).unwrap();
            assert_eq!(brand, step.brand, "{what}");
        }
        fs::remove_dir_all(&root).unwrap();
    }
}

#[test]
fn today_is_an_iso_date() {
    let today = brandforge::devedit::today();
    let parts: Vec<&str> = today.split('-').collect();
    assert_eq!(
        parts.iter().map(|p| p.len()).collect::<Vec<_>>(),
        [4, 2, 2],
        "{today}"
    );
    assert!(parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit())));
}

#[test]
fn no_date_means_today() {
    let root = std::env::temp_dir().join(format!("brandforge-dev-today-{}", std::process::id()));
    let kit = root.join("kit");
    copy_dir(&golden(), &kit);
    let kit_text = kit.to_str().unwrap();
    let run = |args: &[&str]| {
        let status = Command::new(env!("CARGO_BIN_EXE_brandforge"))
            .arg("dev")
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "{args:?}");
    };
    run(&["add-item", kit_text, "a", "--kind", "mark", "--title", "A"]);
    run(&["comment", kit_text, "a", "--author", "Ana", "--text", "Hi"]);
    let brand = fs::read_to_string(kit.join("brand.yaml")).unwrap();
    fs::remove_dir_all(&root).unwrap();
    assert!(
        brand.contains(&format!("date: '{}'", brandforge::devedit::today())),
        "{brand}"
    );
}
