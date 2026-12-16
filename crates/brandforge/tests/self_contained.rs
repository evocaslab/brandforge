//! The crate carries its own templates and schemas (`crates/brandforge/assets/`): nothing in its code reaches into
//! the Python package, so the package can be deleted without touching the binary.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test file")]

use std::fs;
use std::path::{Path, PathBuf};

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read dir") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn crate_code_has_no_path_into_the_python_package() {
    let mut files = Vec::new();
    rust_files(&crate_dir().join("src"), &mut files);
    assert!(files.len() > 10, "found only {} source files", files.len());
    let mut hits = Vec::new();
    for file in files {
        let text = fs::read_to_string(&file).expect("read source");
        for (number, line) in text.lines().enumerate() {
            // Comments may name the Python module a function was ported from; code may not read it.
            if line.trim_start().starts_with("//") {
                continue;
            }
            if line.contains("src/brandforge") || line.contains("../../../") {
                hits.push(format!(
                    "{}:{}: {}",
                    file.display(),
                    number + 1,
                    line.trim()
                ));
            }
        }
    }
    assert!(
        hits.is_empty(),
        "paths outside the crate:\n{}",
        hits.join("\n")
    );
}

#[test]
fn embedded_assets_exist_in_the_crate() {
    for name in [
        "brand.schema.json",
        "brand.schema-2.json",
        "templates/preview.css",
        "templates/preview.js",
        "templates/anim.js",
        "templates/init/brand.yaml",
    ] {
        assert!(crate_dir().join("assets").join(name).is_file(), "{name}");
    }
}

/// While the Python package still exists its copies must equal ours (the schemas are generated from it).
#[test]
fn assets_equal_the_python_package_copies_while_it_exists() {
    let python = crate_dir().join("../../src/brandforge");
    if !python.is_dir() {
        return;
    }
    let mut stack = vec![PathBuf::from("")];
    while let Some(rel) = stack.pop() {
        let dir = crate_dir().join("assets").join(&rel);
        for entry in fs::read_dir(&dir).expect("read assets") {
            let path = entry.expect("entry").path();
            let name = rel.join(path.file_name().expect("name"));
            if path.is_dir() {
                stack.push(name);
            } else {
                let theirs = fs::read(python.join(&name)).expect("python copy");
                assert_eq!(
                    fs::read(&path).expect("read"),
                    theirs,
                    "{} drifted",
                    name.display()
                );
            }
        }
    }
}
