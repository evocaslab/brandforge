//! The house rule `mark-contrast`: the mark and the favicon are visible on the kit's light and dark paper.

#![allow(clippy::unwrap_used, reason = "test file")]

use std::path::{Path, PathBuf};

use brandforge::check::{Finding, run_check};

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

/// The findings of a sample kit whose `file` master is one circle of `colour`; no master is replaced for `None`.
fn findings(tag: &str, master: Option<(&str, &str)>) -> Vec<Finding> {
    let dir = std::env::temp_dir().join(format!("brandforge-mark-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/sample-kit"),
        &dir,
    );
    if let Some((file, colour)) = master {
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 64 64\" role=\"img\" aria-label=\"X\">\
             <title>X</title><circle cx=\"32\" cy=\"32\" r=\"24\" fill=\"{colour}\"/></svg>\n"
        );
        std::fs::write(PathBuf::from(&dir).join("masters").join(file), svg).unwrap();
    }
    let report = run_check(&dir).unwrap();
    let _ = std::fs::remove_dir_all(dir);
    report
        .findings
        .into_iter()
        .filter(|finding| finding.code == "mark-contrast")
        .collect()
}

#[test]
fn the_sample_kit_is_visible_on_both_papers() {
    assert_eq!(findings("sample", None), []);
}

#[test]
fn an_invisible_mark_fails_on_light_paper() {
    let found = findings("mark", Some(("mark.svg", "#FDFDF8")));
    assert_eq!(found.len(), 1, "{found:?}");
    let message = &found.first().unwrap().message;
    assert!(
        message.starts_with("mark on the light paper #FFFFFF: its best colour #FDFDF8 is 1.02:1"),
        "{message}"
    );
    assert!(message.contains("house rule"), "{message}");
}

#[test]
fn a_blank_favicon_fails() {
    let found = findings("favicon", Some(("small-mark.svg", "#FDFDF8")));
    assert!(
        found
            .iter()
            .any(|f| f.message.starts_with("favicon on the light paper")),
        "{found:?}"
    );
}

#[test]
fn a_mark_that_vanishes_on_dark_paper_fails() {
    // `paper.dark` of the sample kit, and no role's light value, so the dark variant keeps it.
    let found = findings("dark", Some(("mark.svg", "#0B1F1E")));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found
            .first()
            .unwrap()
            .message
            .starts_with("mark on the dark paper"),
        "{found:?}"
    );
}
