//! The light kit: a `brand.yaml` with a name, a tagline and one colour builds a mark, a wordmark, a favicon and a
//! README header, all drawn as paths, readable in light and dark, and the same on every run.

#![allow(clippy::unwrap_used, reason = "test file")]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use brandforge::check::{Report, run_check};
use brandforge::load::{load_brand, parse_brand};

const SMALL: &str = "schema: 1\nprofile: cli\nname: example-lint\ntagline: Finds mistakes in example files.\n\
                     mark: {colour: \"#0B7285\"}\n";

fn brandforge(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_brandforge"))
        .args(args)
        .output()
        .unwrap()
}

fn printed(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn scratch(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("brandforge-light-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("brand")).unwrap();
    root
}

/// A kit directory with `text` as its `brand.yaml`, built once.
fn built(name: &str, text: &str) -> PathBuf {
    let root = scratch(name);
    fs::write(root.join("brand/brand.yaml"), text).unwrap();
    let output = brandforge(&["build", root.to_str().unwrap()]);
    assert!(output.status.success(), "{}", printed(&output));
    root
}

fn generated(root: &Path, name: &str) -> String {
    fs::read_to_string(root.join("brand/generated").join(name)).unwrap()
}

fn refused(text: &str) -> String {
    parse_brand(text, None).unwrap_err().to_string()
}

fn codes(report: &Report) -> Vec<&str> {
    report
        .findings
        .iter()
        .map(|finding| finding.code.as_str())
        .collect()
}

#[test]
fn a_name_a_tagline_and_a_colour_build_the_whole_kit() {
    let root = built("whole", SMALL);
    for name in [
        "mark.svg",
        "mark-dark.svg",
        "small-mark.svg",
        "small-mark-dark.svg",
        "wordmark.svg",
        "wordmark-dark.svg",
        "favicon.svg",
        "favicon.ico",
        "banner.svg",
        "banner-dark.svg",
        "readme-header.md",
        "tokens.css",
        "png/apple-touch-icon.png",
        "png/social-1280x640.png",
    ] {
        assert!(
            root.join("brand/generated").join(name).is_file(),
            "{name} is not built"
        );
    }
    assert!(!root.join("brand/generated/extension").exists());
    for name in [
        "mark.svg",
        "wordmark.svg",
        "wordmark-dark.svg",
        "favicon.svg",
        "banner.svg",
    ] {
        let svg = generated(&root, name);
        assert!(!svg.contains("<text"), "{name} needs a font");
        assert!(!svg.contains("font-family"), "{name} needs a font");
    }
    assert!(generated(&root, "tokens.css").contains("#0B7285"));
    assert!(generated(&root, "mark.svg").contains("#0B7285"));
    assert!(!generated(&root, "mark-dark.svg").contains("#0B7285"));
    assert!(generated(&root, "favicon.svg").contains("prefers-color-scheme"));
}

#[test]
fn a_second_build_writes_nothing_and_check_passes() {
    let root = built("again", SMALL);
    let dir = root.to_str().unwrap();
    let stale = brandforge(&["build", dir, "--check"]);
    assert!(stale.status.success(), "{}", printed(&stale));
    let before = fs::metadata(root.join("brand/generated/mark.svg"))
        .unwrap()
        .modified()
        .unwrap();
    assert!(brandforge(&["build", dir]).status.success());
    let after = fs::metadata(root.join("brand/generated/mark.svg"))
        .unwrap()
        .modified()
        .unwrap();
    assert_eq!(before, after);
    let report = run_check(&root.join("brand")).unwrap();
    assert_eq!(codes(&report), ["licence-missing"], "{}", report.to_text());
}

#[test]
fn check_needs_no_built_file_for_a_generated_mark() {
    let root = scratch("unbuilt");
    fs::write(root.join("brand/brand.yaml"), SMALL).unwrap();
    let report = run_check(&root.join("brand")).unwrap();
    assert_eq!(report.error_count(), 0, "{}", report.to_text());
    assert!(codes(&report).contains(&"not-built"));
}

#[test]
fn a_colour_that_fails_names_one_that_passes() {
    for colour in ["#FACC15", "#22C55E", "#38BDF8", "#FFFFFF", "#9CA3AF"] {
        let message = refused(&SMALL.replace("#0B7285", colour));
        assert!(message.contains(colour), "{message}");
        assert!(message.contains("4.5:1"), "{message}");
        let passes = message
            .split_whitespace()
            .rfind(|word| word.starts_with('#') && word.len() == 7)
            .unwrap();
        assert_ne!(passes, colour);
        parse_brand(&SMALL.replace("#0B7285", passes), None).unwrap();
    }
}

#[test]
fn every_passing_colour_reads_in_light_and_dark() {
    for colour in [
        "#000000", "#0B7285", "#7C3AED", "#B91C1C", "#1D4ED8", "#166534", "#4B5563",
    ] {
        let root = scratch(&colour[1..]);
        fs::write(
            root.join("brand/brand.yaml"),
            SMALL.replace("#0B7285", colour),
        )
        .unwrap();
        let report = run_check(&root.join("brand")).unwrap();
        assert_eq!(
            codes(&report),
            ["not-built", "licence-missing"],
            "{colour}: {}",
            report.to_text()
        );
    }
}

#[test]
fn similar_names_get_different_marks_and_a_name_keeps_its_mark() {
    let mark = |name: &str| {
        let brand = parse_brand(&SMALL.replace("example-lint", name), None).unwrap();
        // The title is the name; only the drawing counts.
        let svg = brand.made.get("generated/mark.svg").unwrap().clone();
        svg.split_once("</title>").unwrap().1.to_owned()
    };
    // The same letters (EL) in one colour: the tile tells them apart.
    assert_ne!(mark("example-lint"), mark("example-lib"));
    let names = ["example-lint", "example-build", "example-run", "sample"];
    let marks: BTreeSet<String> = names.iter().map(|name| mark(name)).collect();
    assert_eq!(marks.len(), names.len());
    assert_eq!(mark("example-lint"), mark("example-lint"));
}

#[test]
fn letters_and_shape_can_be_chosen() {
    let with = |extra: &str| SMALL.replace("\"#0B7285\"", &format!("\"#0B7285\", {extra}"));
    let svg = |text: &str| {
        let brand = parse_brand(text, None).unwrap();
        brand.made.get("generated/mark.svg").unwrap().clone()
    };
    assert!(svg(&with("shape: circle")).contains("<circle"));
    assert_ne!(
        svg(&with("shape: circle, letters: xy")),
        svg(&with("shape: circle"))
    );
    assert!(refused(&with("letters: ABCD")).contains("letters"));
    assert!(refused(&with("letters: 漢")).contains("cannot draw"));
    assert!(refused(&with("shape: star")).contains("shape"));
}

#[test]
fn a_kit_with_roles_asks_for_a_mark_without_a_colour() {
    let roles = "roles:\n  primary: {light: \"#1D4ED8\", dark: \"#93C5FD\"}\n  \
                 paper: {light: \"#FFFFFF\", dark: \"#0D1117\"}\n";
    let text = SMALL.replace("mark: {colour: \"#0B7285\"}\n", "mark: {}\n") + roles;
    let brand = parse_brand(&text, None).unwrap();
    assert!(
        brand
            .made
            .get("generated/mark.svg")
            .unwrap()
            .contains("#1D4ED8")
    );
    assert_eq!(brand.roles.len(), 2);
    let both = SMALL.to_owned() + roles;
    assert!(refused(&both).contains("keep one of the two"));
    let neither = SMALL.replace("{colour: \"#0B7285\"}", "{}");
    assert!(refused(&neither).contains("mark"), "{}", refused(&neither));
}

#[test]
fn a_drawn_mark_wins() {
    let root = scratch("drawn");
    fs::create_dir_all(root.join("brand/masters")).unwrap();
    let own = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 64 64\"><path fill=\"#0B7285\" \
               d=\"M0 0H64V64H0Z\"/></svg>\n";
    fs::write(root.join("brand/masters/mark.svg"), own).unwrap();
    let text = SMALL.to_owned() + "assets:\n  - {id: mark, form: mark, path: masters/mark.svg}\n";
    fs::write(root.join("brand/brand.yaml"), text).unwrap();
    assert!(load_brand(&root.join("brand")).unwrap().made.is_empty());
    let output = brandforge(&["build", root.to_str().unwrap()]);
    assert!(output.status.success(), "{}", printed(&output));
    assert!(!root.join("brand/generated/mark.svg").exists());
    // The name is still set, with the font in the binary.
    assert!(generated(&root, "banner.svg").matches("<path").count() > 1);
}

#[test]
fn schema_2_and_migrate_say_that_the_key_is_schema_1() {
    assert!(refused(&SMALL.replace("schema: 1", "schema: 2")).contains("needs `schema: 1`"));
    let root = scratch("migrate");
    fs::write(root.join("brand/brand.yaml"), SMALL).unwrap();
    let output = brandforge(&["migrate", root.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    assert!(printed(&output).contains("`mark:`"), "{}", printed(&output));
    let kept = fs::read_to_string(root.join("brand/brand.yaml")).unwrap();
    assert_eq!(kept, SMALL);
}

#[test]
fn a_kit_without_the_key_is_not_touched() {
    let message = refused("schema: 1\nname: example-lint\ntagline: Finds mistakes.\n");
    assert!(message.contains("roles"), "{message}");
}

#[test]
fn init_light_writes_one_small_file_that_builds() {
    let root = scratch("init");
    let dir = root.to_str().unwrap();
    let name = "Example \"Lint\": one";
    let init = |colour: &str| {
        brandforge(&[
            "init",
            dir,
            "--light",
            "--name",
            name,
            "--tagline",
            "Finds mistakes: all of them.",
            "--colour",
            colour,
        ])
    };
    let pale = init("#FACC15");
    assert_eq!(pale.status.code(), Some(2));
    assert!(printed(&pale).contains("passes"), "{}", printed(&pale));
    assert!(!root.join("brand/brand.yaml").exists());
    let done = init("#0B7285");
    assert!(done.status.success(), "{}", printed(&done));
    let files: Vec<_> = fs::read_dir(root.join("brand")).unwrap().collect();
    assert_eq!(files.len(), 1);
    assert_eq!(load_brand(&root.join("brand")).unwrap().name["en"], name);
    assert!(brandforge(&["build", dir]).status.success());
    assert_eq!(init("#0B7285").status.code(), Some(2), "needs --force");
    let alone = brandforge(&["init", dir, "--light", "--name", name]);
    assert_eq!(alone.status.code(), Some(2));
}

#[test]
fn the_book_and_the_readme_logo_take_a_generated_mark() {
    let root = built("book", SMALL);
    let dir = root.to_str().unwrap();
    for command in ["book", "readme-logo"] {
        let output = brandforge(&[command, dir]);
        assert!(output.status.success(), "{command}: {}", printed(&output));
    }
    assert!(
        root.join("brand/readme-logo/logo-fallback-2x.png")
            .is_file()
    );
}
