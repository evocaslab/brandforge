//! Cut-over acceptance: the shipped binary, run as a user would, on the golden sample kit (`tests/golden/sample-kit`).
//! `build` twice leaves no diff, the tree equals the golden corpus byte for byte, and `check`, `book` and `report`
//! agree with it. Nothing here runs Python.

#![allow(clippy::unwrap_used, reason = "test file")]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn brandforge(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_brandforge"))
        .args(args)
        .output()
        .unwrap()
}

fn ok(args: &[&str]) -> String {
    let output = brandforge(args);
    assert!(
        output.status.success(),
        "{args:?}: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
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

/// The sample kit's sources only (no `generated/`), as a user's repo has them.
fn fresh_kit(root: &Path) -> PathBuf {
    let kit = root.join("kit");
    for name in ["book", "fonts", "legal", "masters"] {
        copy_dir(&golden().join(name), &kit.join(name));
    }
    fs::copy(golden().join("brand.yaml"), kit.join("brand.yaml")).unwrap();
    kit
}

/// Every file under `dir`, by relative path.
fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        for entry in fs::read_dir(&current).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let name = path.strip_prefix(dir).unwrap().display().to_string();
                files.insert(name, fs::read(&path).unwrap());
            }
        }
    }
    files
}

fn scratch(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("brandforge-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn build_twice_has_no_diff_and_equals_the_golden_corpus() {
    let root = scratch("accept-build");
    let kit = fresh_kit(&root);
    let dir = kit.to_str().unwrap();
    ok(&["build", dir]);
    ok(&["book", dir]); // `build` keeps the page `book` writes; the golden corpus holds both
    let first = snapshot(&kit.join("generated"));
    let second_run = ok(&["build", dir]);
    assert!(second_run.contains("0 written, "), "{second_run}");
    ok(&["book", dir]);
    assert_eq!(
        first,
        snapshot(&kit.join("generated")),
        "second build changed files"
    );
    assert!(ok(&["build", "--check", dir]).contains("0 stale"));

    let want = snapshot(&golden().join("generated"));
    let got_names: Vec<&String> = first.keys().collect();
    let want_names: Vec<&String> = want.keys().collect();
    assert_eq!(got_names, want_names, "file lists differ");
    for (name, bytes) in &want {
        assert!(
            first[name] == *bytes,
            "generated/{name} differs from the golden corpus"
        );
    }
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn check_book_and_report_agree_with_the_golden_kit() {
    let root = scratch("accept-misc");
    let kit = fresh_kit(&root);
    let dir = kit.to_str().unwrap();
    ok(&["build", dir]);
    ok(&["check", "--strict", dir]);

    let fragment = root.join("fragment.html");
    ok(&["book", dir, "--fragment", fragment.to_str().unwrap()]);
    assert_eq!(
        fs::read(&fragment).unwrap(),
        fs::read(golden().join("brand-book-fragment.html")).unwrap(),
        "book fragment"
    );
    let book = kit.join("generated/brand-book.html");
    ok(&["book", dir]);
    let before = fs::read(&book).unwrap();
    ok(&["book", dir]);
    assert_eq!(fs::read(&book).unwrap(), before, "book rewrote the page");
    assert_eq!(
        before,
        fs::read(golden().join("generated/brand-book.html")).unwrap()
    );

    let repos = root.join("repos");
    copy_dir(&kit, &repos.join("o/full/brand"));
    let registry = root.join("work.yaml");
    fs::write(&registry, "repos:\n  - url: https://github.com/o/full\n").unwrap();
    let untouched = snapshot(&repos);
    let report = ok(&[
        "report",
        registry.to_str().unwrap(),
        "--repos-root",
        repos.to_str().unwrap(),
    ]);
    assert_eq!(snapshot(&repos), untouched, "report changed a repo");
    assert!(
        report.contains("o/full: ok (kit brand, profile web, 0 errors, 0 warnings)"),
        "{report}"
    );
    fs::remove_dir_all(&root).unwrap();
}
