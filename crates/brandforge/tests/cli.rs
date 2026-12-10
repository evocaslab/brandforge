//! The binary prints what the Python CLI prints (vectors: `tests/parity_vectors.py`).

#![allow(clippy::unwrap_used, reason = "test file")]

use std::process::{Command, Output};

fn brandforge(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_brandforge"))
        .args(args)
        .output()
        .unwrap()
}

fn stdout(args: &[&str]) -> String {
    let output = brandforge(args);
    assert!(output.status.success(), "{args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn formats_matches_python() {
    assert_eq!(
        stdout(&["formats"]),
        include_str!("../../../tests/data/parity/formats.txt")
    );
    assert_eq!(
        stdout(&["formats", "--json"]),
        include_str!("../../../tests/data/parity/formats.json")
    );
}

#[test]
fn version_names_the_package_version() {
    assert_eq!(
        stdout(&["--version"]),
        format!("brandforge {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn usage_errors_exit_2() {
    for args in [&[][..], &["nope"], &["formats", "--nope"]] {
        assert_eq!(brandforge(args).status.code(), Some(2), "{args:?}");
    }
}

#[test]
fn format_names_match_the_model() {
    let names: Vec<&str> = brandforge::formats::REGISTRY
        .iter()
        .map(|format| format.name)
        .collect();
    assert_eq!(names, brandforge::model::EXPORT_NAMES);
}
