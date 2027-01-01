//! The artwork licence and trademark notice: `check` findings, the book section and the REUSE snippet.

#![allow(clippy::unwrap_used, reason = "test file")]

use crate::temp_folder::TempFolder;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn brandforge(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_brandforge"))
        .args(args)
        .output()
        .unwrap()
}

fn golden() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/sample-kit")
}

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

/// A scratch repo whose `brand/` is the sample kit, with `edit` applied to its `brand.yaml`.
fn repo(tag: &str, edit: impl Fn(&str) -> String) -> TempFolder {
    let root = TempFolder::new(&format!("legal-{tag}")).unwrap();
    let kit = root.join("brand");
    for name in ["book", "fonts", "legal", "masters"] {
        copy_dir(&golden().join(name), &kit.join(name));
    }
    let yaml = std::fs::read_to_string(golden().join("brand.yaml")).unwrap();
    std::fs::write(kit.join("brand.yaml"), edit(&yaml)).unwrap();
    root
}

/// The sample `brand.yaml` without its `legal:` block.
fn without_legal(yaml: &str) -> String {
    let start = yaml.find("\nlegal:\n").unwrap();
    let end = yaml[start + 1..]
        .find("\n\n")
        .map_or(yaml.len(), |n| start + 1 + n);
    format!("{}{}", &yaml[..start], &yaml[end..])
}

fn check(root: &Path, strict: bool) -> (Option<i32>, String) {
    let kit = root.join("brand");
    let mut args = vec!["check", kit.to_str().unwrap(), "--json"];
    if strict {
        args.push("--strict");
    }
    let output = brandforge(&args);
    (
        output.status.code(),
        String::from_utf8(output.stdout).unwrap(),
    )
}

#[test]
fn a_kit_without_legal_fails_strict_only() {
    let root = repo("none", without_legal);
    let (plain, out) = check(&root, false);
    assert_eq!(plain, Some(0), "{out}");
    assert!(out.contains("licence-missing"), "{out}");
    let (strict, _) = check(&root, true);
    assert_eq!(strict, Some(1));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn the_sample_kit_passes_strict() {
    let root = repo("ok", str::to_owned);
    assert!(
        brandforge(&["build", root.to_str().unwrap()])
            .status
            .success()
    );
    let (code, out) = check(&root, true);
    assert_eq!(code, Some(0), "{out}");
    assert!(!out.contains("licence-"), "{out}");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_licence_ref_without_its_text_is_an_error() {
    let root = repo("text", |yaml| {
        yaml.replace("  license_file: legal/all-rights-reserved.txt\n", "")
    });
    let (code, out) = check(&root, false);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("licence-text-missing"), "{out}");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn the_book_shows_the_notice_in_both_languages_and_both_themes() {
    let root = repo("book", str::to_owned);
    let kit = root.join("brand");
    assert!(
        brandforge(&["build", kit.to_str().unwrap()])
            .status
            .success()
    );
    assert!(
        brandforge(&["book", root.to_str().unwrap()])
            .status
            .success()
    );
    let page = std::fs::read_to_string(kit.join("generated/brand-book.html")).unwrap();
    assert!(page.contains("Use of the name and logo"));
    assert!(page.contains("are trademarks of Example Co"));
    assert!(page.contains("торговельними марками"));
    // The section carries no colour of its own: it follows the page's light and dark variables.
    assert!(page.contains("prefers-color-scheme:dark"));
    assert!(page.contains("[data-theme=\"dark\"]"));
    let section = &page[page.find("id=\"legal\"").unwrap()..];
    let section = &section[..section.find("</section>").unwrap()];
    assert!(
        !section.contains("style=") && !section.contains('#'),
        "{section}"
    );
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn the_snippet_makes_reuse_lint_pass_on_a_scratch_repo() {
    let root = repo("reuse", str::to_owned);
    let kit = root.join("brand");
    assert!(
        brandforge(&["build", kit.to_str().unwrap()])
            .status
            .success()
    );
    let snippet = std::fs::read_to_string(kit.join("generated/REUSE.snippet.toml")).unwrap();
    assert!(snippet.contains("brand/generated/**"), "{snippet}");
    assert!(snippet.contains("brand/masters/"), "{snippet}");
    let body = snippet
        .lines()
        .filter(|line| !line.starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    // Everything else in the scratch repo is covered by one catch-all, as in a real repo's REUSE.toml.
    let toml = format!(
        "version = 1\n\n[[annotations]]\npath = \"**\"\nprecedence = \"closest\"\n\
         SPDX-FileCopyrightText = \"2026 Example Co\"\nSPDX-License-Identifier = \"MIT\"\n\n{body}"
    );
    std::fs::write(root.join("REUSE.toml"), toml).unwrap();
    std::fs::create_dir_all(root.join("LICENSES")).unwrap();
    std::fs::copy(
        golden().join("legal/all-rights-reserved.txt"),
        root.join("LICENSES/LicenseRef-All-Rights-Reserved.txt"),
    )
    .unwrap();
    std::fs::write(root.join("LICENSES/MIT.txt"), "MIT License\n").unwrap();
    let lint = match Command::new("reuse")
        .arg("--root")
        .arg(&*root)
        .arg("lint")
        .output()
    {
        Ok(lint) => lint,
        Err(error) => {
            assert!(
                std::env::var_os("BRANDFORGE_REQUIRE_TOOLS").is_none(),
                "reuse is not installed and BRANDFORGE_REQUIRE_TOOLS is set: {error}"
            );
            eprintln!("reuse is not installed: lint step skipped (q-reuse runs it on the repo)");
            std::fs::remove_dir_all(&root).unwrap();
            return;
        }
    };
    let text = String::from_utf8_lossy(&lint.stdout);
    assert!(
        lint.status.success(),
        "{text}{}",
        String::from_utf8_lossy(&lint.stderr)
    );
    std::fs::remove_dir_all(&root).unwrap();
}
