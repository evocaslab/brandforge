//! `icons.source`: the touch icon and icon-192/512 come from the chosen master, not from the first `mark`. The org
//! fixture's `mark` is transparent; the `app-icon` master added here is an opaque square.

#![allow(clippy::unwrap_used, reason = "test file")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use resvg::tiny_skia::Pixmap;

const APP_ICON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" role="img" aria-label="Example Org"><title>Example Org</title><rect width="64" height="64" fill="#B45309"/></svg>"##;

fn brandforge(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_brandforge"))
        .args(args)
        .output()
        .unwrap()
}

fn ok(args: &[&str]) {
    let output = brandforge(args);
    assert!(
        output.status.success(),
        "{args:?}: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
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

/// A copy of the org fixture with the opaque `app-icon` asset added; `icons_yaml` replaces its `icons:` block.
fn kit(name: &str, icons_yaml: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("brandforge-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    copy_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/org-kit"),
        &root,
    );
    fs::write(root.join("masters/app-icon.svg"), APP_ICON).unwrap();
    let yaml = fs::read_to_string(root.join("brand.yaml")).unwrap();
    let yaml = yaml
        .replace(
            "  - {id: circle-safe,",
            "  - {id: app-icon, form: still, path: masters/app-icon.svg, label: {en: App icon}}\n  - {id: circle-safe,",
        )
        .replace("icons:\n  background_role: paper\n", icons_yaml);
    fs::write(root.join("brand.yaml"), yaml).unwrap();
    root
}

fn png(kit: &Path, name: &str) -> Pixmap {
    Pixmap::decode_png(&fs::read(kit.join("generated/png").join(name)).unwrap()).unwrap()
}

fn has_transparent_pixel(pixmap: &Pixmap) -> bool {
    pixmap.pixels().iter().any(|pixel| pixel.alpha() < 255)
}

#[test]
fn the_default_renders_the_icons_from_the_transparent_mark() {
    let root = kit("icon-default", "icons:\n  background_role: paper\n");
    ok(&["build", root.to_str().unwrap()]);
    assert!(has_transparent_pixel(&png(&root, "icon-192.png")));
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_source_master_is_used_as_drawn_for_the_touch_icon_and_the_app_icons() {
    let root = kit(
        "icon-source",
        "icons:\n  background_role: paper\n  source: app-icon\n",
    );
    // The header mark animates as well as being transparent; neither may reach the app icons.
    let mark = root.join("masters/mark.svg");
    let svg = fs::read_to_string(&mark).unwrap().replace(
        "</svg>",
        r#"<style>@keyframes blink{from{opacity:0}to{opacity:1}}circle{animation:blink 1s}@media (prefers-reduced-motion:reduce){circle{animation:none}}</style></svg>"#,
    );
    fs::write(&mark, svg).unwrap();
    ok(&["build", root.to_str().unwrap()]);
    for (name, size) in [
        ("apple-touch-icon.png", 180),
        ("icon-192.png", 192),
        ("icon-512.png", 512),
    ] {
        let icon = png(&root, name);
        assert_eq!((icon.width(), icon.height()), (size, size), "{name}");
        assert!(!has_transparent_pixel(&icon), "{name} must be opaque");
        // Used as drawn: the corner is the master's own colour (accent #B45309), not the paper background.
        let corner = icon.pixel(0, 0).unwrap();
        assert_eq!(
            (corner.red(), corner.green(), corner.blue()),
            (0xB4, 0x53, 0x09),
            "{name} corner"
        );
    }
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn an_unknown_source_is_a_problem() {
    let root = kit(
        "icon-unknown",
        "icons:\n  background_role: paper\n  source: nope\n",
    );
    let output = brandforge(&["check", root.to_str().unwrap()]);
    assert!(!output.status.success());
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        text.contains("icons.source: unknown asset 'nope'"),
        "{text}"
    );
    fs::remove_dir_all(&root).unwrap();
}
