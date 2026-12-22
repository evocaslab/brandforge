//! `profile: org`: the org fixture kit (`tests/fixtures/org-kit`) builds the four GitHub files (an opaque 1024 px
//! avatar, the light and dark profile banner, `generated/github/profile-header.md` and the 1280 x 640 social preview),
//! passes `check --strict`, and a second build changes nothing.

#![allow(clippy::unwrap_used, reason = "test file")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use resvg::tiny_skia::Pixmap;

const HEADER: &str = "generated/github/profile-header.md";
const AVATAR: &str = "generated/png/avatar-1024.png";
const BANNERS: [&str; 2] = ["generated/banner.svg", "generated/banner-dark.svg"];
const SOCIAL: &str = "generated/png/social-1280x640.png";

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

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/org-kit")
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

fn scratch(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("brandforge-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    copy_dir(&fixture(), &root);
    root
}

#[test]
fn the_fixture_has_no_generated_files_and_is_an_org_kit() {
    assert!(!fixture().join("generated").exists());
    let yaml = fs::read_to_string(fixture().join("brand.yaml")).unwrap();
    assert!(yaml.contains("profile: org"));
}

#[test]
fn the_org_kit_passes_check_strict() {
    let kit = scratch("org-check");
    let dir = kit.to_str().unwrap();
    ok(&["build", dir]);
    ok(&["check", "--strict", dir]);
    fs::remove_dir_all(&kit).unwrap();
}

#[test]
fn build_writes_the_four_github_files_and_a_second_build_changes_nothing() {
    let kit = scratch("org-build");
    let dir = kit.to_str().unwrap();
    ok(&["build", dir]);
    let header = fs::read_to_string(kit.join(HEADER)).unwrap();
    assert!(header.starts_with("<picture>\n"), "{header}");
    assert!(header.contains("prefers-color-scheme: dark"), "{header}");
    assert!(header.contains("alt=\"Example Org\""), "{header}");
    assert!(header.contains("srcset=\"brand/generated/banner-dark.svg\""));
    assert!(header.contains("src=\"brand/generated/banner.svg\""));
    let bytes = fs::read(kit.join(AVATAR)).unwrap();
    let avatar = Pixmap::decode_png(&bytes).unwrap();
    assert_eq!((avatar.width(), avatar.height()), (1024, 1024));
    assert!(
        avatar.pixels().iter().all(|pixel| pixel.alpha() == 255),
        "the avatar must be opaque"
    );
    for banner in BANNERS {
        let svg = fs::read_to_string(kit.join(banner)).unwrap();
        assert!(svg.starts_with("<svg "), "{banner}: {svg}");
    }
    let preview = fs::read(kit.join(SOCIAL)).unwrap();
    assert!(preview.len() < 1_000_000, "{} bytes", preview.len());
    let preview = Pixmap::decode_png(&preview).unwrap();
    assert_eq!((preview.width(), preview.height()), (1280, 640));
    let outputs = [AVATAR, BANNERS[0], BANNERS[1], HEADER, SOCIAL];
    let read = || outputs.map(|file| fs::read(kit.join(file)).unwrap());
    let first = read();
    let second = ok(&["build", dir]);
    assert!(second.contains("0 written, "), "{second}");
    assert!(first == read(), "a second build changed an output");
    assert!(ok(&["build", "--check", dir]).contains("0 stale"));
    fs::remove_dir_all(&kit).unwrap();
}

#[test]
fn build_check_flags_an_edited_profile_header() {
    let kit = scratch("org-stale");
    let dir = kit.to_str().unwrap();
    ok(&["build", dir]);
    fs::write(kit.join(HEADER), "edited\n").unwrap();
    let output = brandforge(&["build", "--check", dir]);
    assert!(String::from_utf8_lossy(&output.stdout).contains("profile-header.md"));
    fs::remove_dir_all(&kit).unwrap();
}

#[test]
fn a_web_kit_gets_no_profile_header() {
    let kit = scratch("org-not");
    let yaml = fs::read_to_string(kit.join("brand.yaml")).unwrap();
    fs::write(
        kit.join("brand.yaml"),
        yaml.replace("profile: org", "profile: web"),
    )
    .unwrap();
    ok(&["build", kit.to_str().unwrap()]);
    assert!(!kit.join(HEADER).exists());
    fs::remove_dir_all(&kit).unwrap();
}
