//! The house rule `mark-contrast`: the mark and the favicon are visible on the kit's light and dark paper.

#![allow(clippy::unwrap_used, reason = "test file")]

use std::path::{Path, PathBuf};

use brandforge::check::{Finding, Severity, run_check};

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

/// A scratch copy of the sample kit.
fn sample_kit(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("brandforge-mark-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/sample-kit"),
        &dir,
    );
    dir
}

/// Replace the master `file` of the kit in `dir` with one that holds `body`.
fn write_master(dir: &Path, file: &str, body: &str) {
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 64 64\" role=\"img\" aria-label=\"X\">\
         <title>X</title>{body}</svg>\n"
    );
    std::fs::write(dir.join("masters").join(file), svg).unwrap();
}

/// The contrast findings of a sample kit whose `file` master holds `body`; no master is replaced for `None`.
fn contrast_findings(tag: &str, master: Option<(&str, &str)>) -> Vec<Finding> {
    let dir = sample_kit(tag);
    if let Some((file, body)) = master {
        write_master(&dir, file, body);
    }
    let report = run_check(&dir).unwrap();
    let _ = std::fs::remove_dir_all(dir);
    report
        .findings
        .into_iter()
        .filter(|finding| finding.code.starts_with("mark-contrast"))
        .collect()
}

/// The `mark-contrast` findings for a master that is one circle of `colour`.
fn findings(tag: &str, master: Option<(&str, &str)>) -> Vec<Finding> {
    let circle = master.map(|(file, colour)| {
        (
            file,
            format!("<circle cx=\"32\" cy=\"32\" r=\"24\" fill=\"{colour}\"/>"),
        )
    });
    contrast_findings(
        tag,
        circle.as_ref().map(|(file, body)| (*file, body.as_str())),
    )
    .into_iter()
    .filter(|finding| finding.code == "mark-contrast")
    .collect()
}

/// `(severity, the paper)` of each finding for a mark made of `body`.
fn judged(tag: &str, body: &str) -> Vec<(Severity, &'static str)> {
    contrast_findings(tag, Some(("mark.svg", body)))
        .iter()
        .map(|finding| {
            let paper = if finding.message.contains("dark paper") {
                "dark"
            } else {
                "light"
            };
            (finding.severity, paper)
        })
        .collect()
}

#[test]
fn a_shape_without_a_fill_is_black() {
    let body = "<circle cx=\"32\" cy=\"32\" r=\"24\"/>";
    assert_eq!(judged("black", body), [(Severity::Error, "dark")]);
}

#[test]
fn named_rgb_and_eight_digit_colours_are_resolved() {
    for (tag, colour) in [
        ("named", "ivory"),
        ("rgb", "rgb(253, 253, 248)"),
        ("alpha", "#FDFDF8FF"),
    ] {
        let body = format!("<circle cx=\"32\" cy=\"32\" r=\"24\" fill=\"{colour}\"/>");
        assert_eq!(judged(tag, &body), [(Severity::Error, "light")], "{colour}");
    }
}

#[test]
fn a_colour_that_cannot_be_resolved_is_a_note() {
    for (tag, colour) in [("var", "var(--brand)"), ("current", "currentColor")] {
        let body = format!("<circle cx=\"32\" cy=\"32\" r=\"24\" fill=\"{colour}\"/>");
        let found = contrast_findings(tag, Some(("mark.svg", &body)));
        assert_eq!(found.len(), 1, "{colour}: {found:?}");
        let note = found.first().unwrap();
        assert_eq!(note.severity, Severity::Note, "{found:?}");
        assert!(note.message.contains("not judged"), "{found:?}");
    }
}

#[test]
fn what_is_never_painted_is_not_counted() {
    let body = "<defs><rect id=\"u\" width=\"9\" height=\"9\" fill=\"#333333\"/></defs>\
                <mask id=\"m\"><rect width=\"9\" height=\"9\" fill=\"#333333\"/></mask>\
                <clipPath id=\"c\"><rect width=\"9\" height=\"9\" fill=\"#333333\"/></clipPath>\
                <rect width=\"9\" height=\"9\" fill=\"#333333\" opacity=\"0.001\"/>\
                <circle cx=\"32\" cy=\"32\" r=\"24\" fill=\"#FDFDF8\"/>";
    assert_eq!(judged("unpainted", body), [(Severity::Error, "light")]);
}

#[test]
fn own_dark_colours_replace_the_base_ones() {
    // #888888 reads on both papers; the dark style turns it into the dark paper itself.
    let body = "<style>.m{fill:#888888}@media (prefers-color-scheme: dark){.m{fill:#0B1F1E}}</style>\
                <circle class=\"m\" cx=\"32\" cy=\"32\" r=\"24\"/>";
    assert_eq!(judged("replaced", body), [(Severity::Error, "dark")]);
}

/// The severity of each finding for a mark in `grey` on the sample kit's white paper.
fn severities(tag: &str, grey: &str) -> Vec<Severity> {
    findings(tag, Some(("mark.svg", grey)))
        .iter()
        .map(|finding| finding.severity)
        .collect()
}

#[test]
fn a_mark_under_1_5_to_1_is_an_error() {
    // 1.497:1 on white.
    assert_eq!(severities("under-low", "#D3D3D3"), [Severity::Error]);
}

#[test]
fn a_mark_just_over_1_5_to_1_is_a_warning() {
    // 1.512:1 on white.
    assert_eq!(severities("over-low", "#D2D2D2"), [Severity::Warning]);
}

#[test]
fn a_mark_just_under_3_to_1_is_a_warning() {
    // 2.995:1 on white.
    assert_eq!(severities("under-high", "#959595"), [Severity::Warning]);
}

#[test]
fn a_mark_just_over_3_to_1_passes() {
    // 3.03:1 on white.
    assert_eq!(severities("over-high", "#949494"), []);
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

/// Drawings that show nothing at all, however they get there.
const BLANK: [(&str, &str); 5] = [
    ("empty", ""),
    (
        "transparent",
        "<rect width=\"64\" height=\"64\" fill=\"#333333\" fill-opacity=\"0\"/>",
    ),
    (
        "hidden",
        "<rect width=\"64\" height=\"64\" fill=\"#333333\" display=\"none\"/>",
    ),
    (
        "outside",
        "<circle cx=\"500\" cy=\"500\" r=\"24\" fill=\"#333333\"/>",
    ),
    (
        "speck",
        "<circle cx=\"32\" cy=\"32\" r=\"0.1\" fill=\"#333333\"/>",
    ),
];

#[test]
fn a_blank_mark_is_an_error() {
    for (tag, body) in BLANK {
        let found = contrast_findings(&format!("blank-{tag}"), Some(("mark.svg", body)));
        assert_eq!(found.len(), 1, "{tag}: {found:?}");
        let finding = found.first().unwrap();
        assert_eq!(finding.severity, Severity::Error, "{tag}: {found:?}");
        assert!(
            finding.message.starts_with("mark: it is blank"),
            "{found:?}"
        );
    }
}

#[test]
fn a_favicon_with_nothing_in_it_is_an_error() {
    let found = contrast_findings("blank-favicon", Some(("small-mark.svg", "")));
    assert!(
        found
            .iter()
            .any(|f| f.severity == Severity::Error && f.message.starts_with("favicon: it is blank")),
        "{found:?}"
    );
}

/// Blankness does not depend on the paper.
#[test]
fn a_blank_mark_fails_without_a_paper_role() {
    let dir = sample_kit("blank-no-paper");
    let brand = dir.join("brand.yaml");
    let renamed = std::fs::read_to_string(&brand)
        .unwrap()
        .replace("paper", "page");
    std::fs::write(brand, renamed).unwrap();
    write_master(&dir, "mark.svg", "");
    let report = run_check(&dir).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    for (code, severity) in [
        ("mark-contrast", Severity::Error),
        ("mark-contrast-none", Severity::Warning),
    ] {
        assert!(
            report
                .findings
                .iter()
                .any(|f| f.code == code && f.severity == severity),
            "{code}: {:?}",
            report.findings
        );
    }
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
