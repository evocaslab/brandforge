//! Text rules for `tagline`, `mission` and `vision`: one passing kit and one failing kit per rule, each finding
//! naming the field and the language.

#![allow(clippy::unwrap_used, reason = "test file")]

use std::path::{Path, PathBuf};
use std::process::Command;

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

/// The `check --json` output of a sample kit whose top-level `field` is replaced by `en` (and a short `uk`).
fn check_with(tag: &str, fields: &[(&str, &str)]) -> String {
    let dir =
        std::env::temp_dir().join(format!("brandforge-identity-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&golden(), &dir);
    let yaml = std::fs::read_to_string(dir.join("brand.yaml")).unwrap();
    let mut kept = Vec::new();
    let mut skipping = false;
    for line in yaml.lines() {
        if !line.starts_with([' ', '\t']) {
            skipping = fields
                .iter()
                .any(|(name, _)| line.starts_with(&format!("{name}:")));
        }
        if !skipping {
            kept.push(line.to_owned());
        }
    }
    for (name, en) in fields {
        kept.push(format!(
            "{name}: {{en: \"{en}\", uk: \"Короткий рядок: {name}.\"}}"
        ));
    }
    std::fs::write(dir.join("brand.yaml"), kept.join("\n") + "\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_brandforge"))
        .args(["check", "--strict", "--json", dir.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    String::from_utf8(output.stdout).unwrap()
}

#[track_caller]
fn finds(out: &str, code: &str, place: &str) {
    assert!(out.contains(code), "{code} missing: {out}");
    assert!(out.contains(place), "{place} missing: {out}");
}

#[test]
fn texts_inside_the_limits_pass() {
    let out = check_with(
        "pass",
        &[
            ("tagline", "One two three four five six seven eight"),
            ("description", "A sample kit for tests."),
            ("mission", "Gives people tools, e.g. a small one."),
            (
                "vision",
                "No drawing disagrees with version 2.0 of its source.",
            ),
        ],
    );
    for code in [
        "tagline-too-long",
        "tagline-repeats-description",
        "mission-sentences",
        "vision-sentences",
        "mission-too-long",
        "config-invalid",
    ] {
        assert!(!out.contains(code), "{code}: {out}");
    }
}

#[test]
fn a_tagline_over_eight_words_is_reported() {
    let out = check_with(
        "long-tagline",
        &[("tagline", "One two three four five six seven eight nine")],
    );
    finds(&out, "tagline-too-long", "tagline.en");
}

#[test]
fn a_tagline_equal_to_the_description_is_reported() {
    let out = check_with(
        "same",
        &[
            ("tagline", "Small tools that last."),
            ("description", "small tools that last"),
        ],
    );
    finds(&out, "tagline-repeats-description", "tagline.en");
}

#[test]
fn a_mission_of_two_sentences_is_reported() {
    let out = check_with(
        "mission-two",
        &[("mission", "Makes tools. Keeps them small.")],
    );
    finds(&out, "mission-sentences", "mission.en");
}

#[test]
fn a_vision_of_two_sentences_is_reported() {
    let out = check_with(
        "vision-two",
        &[("vision", "Tools last! People rely on them.")],
    );
    finds(&out, "vision-sentences", "vision.en");
}

#[test]
fn a_mission_over_thirty_five_words_is_reported() {
    let long = format!("Makes {}.", vec!["tools"; 35].join(" "));
    let out = check_with("mission-long", &[("mission", &long)]);
    finds(&out, "mission-too-long", "mission.en");
}
