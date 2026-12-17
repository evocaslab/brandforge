//! `report` against the Python output (vectors: `tests/cli_cases.py`).
//!
//! The counts come from the Rust `check`, so this also pins that it counts what the Python one does.

#![allow(clippy::unwrap_used, reason = "test file")]

use std::fs;
use std::path::{Path, PathBuf};

use brandforge::report::{check_counts, make_report, to_json, to_text};

const WORK: &str = include_str!("../../../tests/data/parity/report-work.yaml");
const PERSONAL: &str = include_str!("../../../tests/data/parity/report-personal.yaml");
const TEXT: &str = include_str!("../../../tests/data/parity/report.txt");
const JSON: &str = include_str!("../../../tests/data/parity/report.json");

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

/// The tree `report_tree` in `tests/cli_cases.py` makes.
fn tree(root: &Path) {
    let shared = root.join("reg/shared");
    fs::create_dir_all(&shared).unwrap();
    fs::write(shared.join("work.yaml"), WORK).unwrap();
    fs::write(shared.join("personal.yaml"), PERSONAL).unwrap();
    let repos = root.join("repos");
    let kit = repos.join("o/golden");
    for name in ["masters", "book", "fonts", "legal"] {
        copy_dir(&golden().join(name), &kit.join(name));
    }
    fs::copy(golden().join("brand.yaml"), kit.join("brand.yaml")).unwrap();
    copy_dir(&golden(), &repos.join("o/full/brand"));
    fs::create_dir_all(repos.join("o/bad/brand")).unwrap();
    fs::write(repos.join("o/bad/brand/brand.yaml"), "- a list\n").unwrap();
    fs::create_dir_all(repos.join("o/plain/web")).unwrap();
    fs::write(repos.join("o/plain/web/package.json"), "{}").unwrap();
    fs::create_dir_all(repos.join("o/empty")).unwrap();
    fs::create_dir_all(repos.join("p/site")).unwrap();
}

#[test]
fn report_matches_python() {
    let root = std::env::temp_dir().join(format!("brandforge-report-{}", std::process::id()));
    tree(&root);
    let root_text = root.to_str().unwrap();
    let items = make_report(&root.join("reg"), Some(&root.join("repos")), &check_counts).unwrap();
    let text = to_text(&items).replace(root_text, "<ROOT>");
    let json = to_json(&items, 1).unwrap().replace(root_text, "<ROOT>");
    fs::remove_dir_all(&root).unwrap();
    assert_eq!(format!("{text}\n"), TEXT);
    assert_eq!(format!("{json}\n"), JSON);
}

#[test]
fn a_registry_directory_without_files_is_refused() {
    let root = std::env::temp_dir().join(format!("brandforge-report-none-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let error = make_report(&root, None, &|_| (0, 0)).unwrap_err();
    fs::remove_dir_all(&root).unwrap();
    assert!(
        error.starts_with("no work.yaml or personal.yaml in "),
        "{error}"
    );
}
