//! `brandforge dev sketch` on the org fixture kit: three `development:` variants and a contact sheet that pass the
//! SVG safety and size checks of the crate, and a second run changes nothing.

#![allow(clippy::unwrap_used, reason = "test file")]

use crate::temp_folder::TempFolder;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use brandforge::load::load_brand;
use brandforge::svgtools::{self, scan_safety};

const VARIANTS: [&str; 3] = ["solid", "ring", "bar"];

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

fn scratch(name: &str) -> TempFolder {
    let root = TempFolder::new(name).unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/org-kit");
    copy_dir(&fixture, &root);
    root
}

fn sketch<'a>(dir: &'a str, item: &'a str, rest: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec!["dev", "sketch", dir, item, "--author", "Ana"];
    args.extend_from_slice(rest);
    args
}

#[test]
fn sketch_writes_three_safe_variants_within_budget_and_a_contact_sheet() {
    for (shape, letters) in [
        ("circle", "EO"),
        ("square", "WMW"),
        ("rounded", "Q"),
        ("hexagon", "Ж"),
    ] {
        let kit = scratch(&format!("sketch-{shape}"));
        let dir = kit.to_str().unwrap();
        ok(&["build", dir]);
        let args = sketch(dir, "monogram", &["--letters", letters, "--shape", shape]);
        ok(&args);
        ok(&["build", dir]);
        ok(&["check", "--strict", dir]);

        let brand = load_brand(&kit).unwrap();
        let items = &brand.development.as_ref().unwrap().items;
        assert_eq!(items.len(), 1);
        let paths: Vec<&str> = items[0]
            .variants
            .iter()
            .map(|v| v.path.as_deref().unwrap())
            .collect();
        assert_eq!(paths, VARIANTS.map(|v| format!("dev/monogram/{v}.svg")));
        let mut drawn = Vec::new();
        for path in paths {
            let svg = fs::read_to_string(kit.join(path)).unwrap();
            assert!(scan_safety(&svg).is_empty(), "{svg}");
            svgtools::parse(&svg).unwrap();
            assert!(svg.contains("viewBox=\"0 0 64 64\""), "{svg}");
            assert!(!svg.contains("<text"), "{svg}");
            assert!(
                u64::try_from(svg.len()).unwrap() <= brand.budgets.svg_bytes,
                "{path}: {} bytes",
                svg.len()
            );
            drawn.push(svg);
        }
        drawn.dedup();
        assert_eq!(drawn.len(), 3, "the candidates must differ");
        let sheet = fs::read_to_string(kit.join("dev/monogram/sheet.html")).unwrap();
        assert_eq!(sheet.matches("<img ").count(), 3 * 2 * 3, "{sheet}");
        assert!(!sheet.contains("<script"));
        ok(&["book", dir]);
        fs::remove_dir_all(&kit).unwrap();
    }
}

#[test]
fn a_second_sketch_changes_nothing() {
    let kit = scratch("sketch-again");
    let dir = kit.to_str().unwrap();
    let args = sketch(dir, "monogram", &["--letters", "EO"]);
    ok(&args);
    let files = [
        "brand.yaml",
        "dev/monogram/solid.svg",
        "dev/monogram/ring.svg",
        "dev/monogram/bar.svg",
        "dev/monogram/sheet.html",
    ];
    let read = || files.map(|file| fs::read(kit.join(file)).unwrap());
    let first = read();
    ok(&args);
    assert!(first == read(), "a second run changed a file");
    fs::remove_dir_all(&kit).unwrap();
}

#[test]
fn a_bad_brief_writes_nothing() {
    let kit = scratch("sketch-bad");
    let dir = kit.to_str().unwrap();
    let before = fs::read(kit.join("brand.yaml")).unwrap();
    for (item, rest) in [
        ("monogram", ["--letters", "ABCD"]),
        ("monogram", ["--letters", "漢"]),
        ("../escape", ["--letters", "EO"]),
    ] {
        assert!(!brandforge(&sketch(dir, item, &rest)).status.success());
    }
    let output = brandforge(&sketch(
        dir,
        "monogram",
        &["--letters", "EO", "--palette", "nope,paper"],
    ));
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(fs::read(kit.join("brand.yaml")).unwrap(), before);
    assert!(!kit.join("dev").exists());
    fs::remove_dir_all(&kit).unwrap();
}

#[test]
fn sketch_refuses_a_conflicting_variant() {
    let kit = scratch("sketch-conflict");
    let dir = kit.to_str().unwrap();
    let args = sketch(dir, "monogram", &["--letters", "EO"]);
    ok(&args);
    // The id `solid` now names another file.
    fs::copy(
        kit.join("dev/monogram/solid.svg"),
        kit.join("dev/monogram/mine.svg"),
    )
    .unwrap();
    let file = kit.join("brand.yaml");
    let text = fs::read_to_string(&file).unwrap();
    let changed = text.replace("dev/monogram/solid.svg", "dev/monogram/mine.svg");
    assert_ne!(changed, text);
    fs::write(&file, &changed).unwrap();

    let output = brandforge(&args);
    assert!(!output.status.success(), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("already exists"),
        "{output:?}"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), changed);
    fs::remove_dir_all(&kit).unwrap();
}
