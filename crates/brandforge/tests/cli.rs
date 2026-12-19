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
        format!(
            "brandforge {} (package evocaslab-brandforge)\n",
            env!("CARGO_PKG_VERSION")
        )
    );
}

#[test]
fn usage_errors_exit_2() {
    for args in [&[][..], &["nope"], &["formats", "--nope"]] {
        assert_eq!(brandforge(args).status.code(), Some(2), "{args:?}");
    }
}

#[test]
fn resolve_gives_the_still_file_under_reduced_motion() {
    let kit = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/golden/sample-kit");
    let args = ["resolve", "animated", "64", "dark", "--dir", kit];
    assert_eq!(stdout(&args), "generated/animated-dark.svg\n");
    assert_eq!(
        stdout(&[&args[..], &["--reduced-motion"]].concat()),
        "generated/still-dark.svg\n"
    );
}

#[test]
fn format_names_match_the_model() {
    let names: Vec<&str> = brandforge::formats::REGISTRY
        .iter()
        .map(|format| format.name)
        .collect();
    assert_eq!(names, brandforge::model::EXPORT_NAMES);
}

#[test]
fn build_reproduces_the_golden_kit_and_is_idempotent() {
    let golden =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/sample-kit");
    let kit = std::env::temp_dir().join(format!("brandforge-build-cli-{}", std::process::id()));
    for name in ["book", "fonts", "legal", "masters"] {
        copy_dir(&golden.join(name), &kit.join(name));
    }
    std::fs::copy(golden.join("brand.yaml"), kit.join("brand.yaml")).unwrap();
    let dir = kit.to_str().unwrap();
    assert!(stdout(&["build", dir]).contains("54 written, 0 unchanged"));
    assert!(stdout(&["build", dir]).contains("0 written, 54 unchanged"));
    assert!(stdout(&["build", "--check", dir]).contains("0 stale"));
    let tokens = kit.join("generated/tokens.css");
    let built = std::fs::read(&tokens).unwrap();
    std::fs::write(&tokens, "damaged").unwrap();
    assert_eq!(
        brandforge(&["build", "--check", dir]).status.code(),
        Some(1)
    );
    assert_eq!(std::fs::read(&tokens).unwrap(), b"damaged");
    std::fs::write(&tokens, built).unwrap();
    for entry in std::fs::read_dir(kit.join("generated")).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            let want =
                std::fs::read(golden.join("generated").join(path.file_name().unwrap())).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), want, "{path:?}");
        }
    }
    std::fs::remove_dir_all(&kit).unwrap();
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}
