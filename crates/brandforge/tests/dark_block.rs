//! A master with its own `prefers-color-scheme: dark` block: what `check` says and what `build` writes.

#![allow(clippy::unwrap_used, reason = "test file")]

use std::path::{Path, PathBuf};
use std::process::Command;

fn copy_dir(from: &Path, to: &Path) {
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

/// A copy of the sample kit whose mark turns `colour` in a dark block.
fn kit(tag: &str, colour: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("brandforge-dark-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/sample-kit"),
        &dir,
    );
    let mark = dir.join("masters/mark.svg");
    let style = format!(
        "<style>@media (prefers-color-scheme: dark){{circle{{stroke:{colour}}}}}</style></svg>"
    );
    let svg = std::fs::read_to_string(&mark)
        .unwrap()
        .replace("</svg>", &style);
    std::fs::write(mark, svg).unwrap();
    dir
}

fn run(args: &[&str], dir: &Path) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_brandforge"))
        .args(args)
        .arg(dir)
        .output()
        .unwrap();
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn a_role_dark_value_in_the_block_is_not_reported() {
    // `primary.dark` of the sample kit.
    let dir = kit("role", "#5EEAD4");
    let out = run(&["check", "--json"], &dir);
    assert!(!out.contains("svg-colour-not-a-role"), "{out}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn another_colour_in_the_block_is_reported() {
    let dir = kit("stray", "#123456");
    let out = run(&["check", "--json"], &dir);
    assert!(out.contains("svg-colour-not-a-role"), "{out}");
    assert!(
        out.contains("#123456 in the dark-scheme block match no role's dark value"),
        "{out}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_dark_variant_remaps_the_master_and_keeps_the_block() {
    // `ink.light`: the block's colour is a light value too, and must not be remapped again.
    let dir = kit("build", "#10231F");
    run(&["build"], &dir);
    let dark = std::fs::read_to_string(dir.join("generated/mark-dark.svg")).unwrap();
    let block = "<style>@media (prefers-color-scheme: dark){circle{stroke:#10231F}}</style>";
    assert!(dark.contains(block), "{dark}");
    assert!(dark.contains("stroke=\"#5EEAD4\""), "{dark}");
    let _ = std::fs::remove_dir_all(dir);
}
