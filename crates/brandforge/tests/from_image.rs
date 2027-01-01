//! `init --from-image <png>`: a 200 px PNG becomes a kit whose `check` passes, with draft masters.

#![allow(clippy::unwrap_used, reason = "test file")]

use crate::temp_folder::TempFolder;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use brandforge::raster::{png_size, render_png};

const LOGO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" fill="#FFFFFF"/><circle cx="32" cy="32" r="25" fill="none" stroke="#02859A" stroke-width="8"/><circle cx="32" cy="32" r="9" fill="#E07B00"/></svg>"##;

fn scratch(name: &str) -> TempFolder {
    TempFolder::new(&format!("img-{name}")).unwrap()
}

fn logo_png(dir: &Path) -> PathBuf {
    let path = dir.join("acme-labs.png");
    fs::write(&path, render_png(LOGO, 200, 200).unwrap()).unwrap();
    path
}

fn run(args: &[&str], path_env: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_brandforge"));
    command.args(args);
    if let Some(path) = path_env {
        command.env("PATH", path);
    }
    command.output().unwrap()
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn init(project: &Path, png: &Path, path_env: &str) -> Output {
    run(
        &[
            "init",
            project.to_str().unwrap(),
            "--from-image",
            png.to_str().unwrap(),
        ],
        Some(path_env),
    )
}

#[test]
fn a_200px_png_becomes_a_kit_that_passes_check() {
    let dir = scratch("plain");
    let png = logo_png(&dir);
    let project = dir.join("project");
    // An empty PATH: no tracer, so the masters are the placeholder draft.
    let made = init(&project, &png, "");
    assert!(made.status.success(), "{}", text(&made));
    let yaml = fs::read_to_string(project.join("brand/brand.yaml")).unwrap();
    assert!(yaml.contains("primary:"), "{yaml}");
    assert!(yaml.contains("draft"), "masters are marked draft: {yaml}");
    assert!(yaml.contains("Acme Labs"), "{yaml}");
    let plain = run(&["check", project.to_str().unwrap()], None);
    assert!(plain.status.success(), "{}", text(&plain));
    let built = run(&["build", project.to_str().unwrap()], None);
    assert!(built.status.success(), "{}", text(&built));
    let strict = run(&["check", project.to_str().unwrap(), "--strict"], None);
    assert!(strict.status.success(), "{}", text(&strict));
}

#[test]
fn the_palette_comes_from_the_image() {
    let dir = scratch("palette");
    let png = logo_png(&dir);
    let made = init(&dir.join("project"), &png, "");
    assert!(made.status.success(), "{}", text(&made));
    let out = text(&made);
    assert!(out.contains("primary: #02859A"), "{out}");
    // The orange is darkened to 3:1 on the paper, so the role holds the adjusted value.
    assert!(out.contains("accent: #D57500"), "{out}");
    assert!(out.contains("no tracer"), "{out}");
}

#[test]
fn a_tracer_on_the_path_gives_a_draft_master() {
    let dir = scratch("trace");
    let png = logo_png(&dir);
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    // A stand-in `vtracer`: writes a small SVG without a viewBox to the `--output` file.
    let fake = bin.join("vtracer");
    fs::write(
        &fake,
        "#!/bin/sh\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = \"--output\" ]; then out=\"$2\"; fi\n  shift\ndone\nprintf '%s' '<svg version=\"1.1\" xmlns=\"http://www.w3.org/2000/svg\" width=\"200\" height=\"200\"><path d=\"M100 20L180 180L20 180Z\" fill=\"#02859A\"/></svg>' > \"$out\"\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let project = dir.join("project");
    let made = init(&project, &png, &format!("{}:/usr/bin:/bin", bin.display()));
    assert!(made.status.success(), "{}", text(&made));
    let out = text(&made);
    assert!(out.contains("traced with vtracer"), "{out}");
    let mark = fs::read_to_string(project.join("brand/masters/mark.svg")).unwrap();
    assert!(mark.contains("viewBox=\"0 0 200 200\""), "{mark}");
    assert!(mark.contains("M100 20L180 180"), "{mark}");
    let checked = run(&["check", project.to_str().unwrap()], None);
    assert!(checked.status.success(), "{}", text(&checked));
}

#[test]
fn an_existing_kit_is_kept_and_a_bad_png_is_refused() {
    let dir = scratch("refuse");
    let png = logo_png(&dir);
    let project = dir.join("project");
    assert!(init(&project, &png, "").status.success());
    let again = init(&project, &png, "");
    assert_eq!(again.status.code(), Some(2), "{}", text(&again));
    let junk = dir.join("junk.png");
    fs::write(&junk, b"not a png").unwrap();
    let bad = init(&dir.join("other"), &junk, "");
    assert_eq!(bad.status.code(), Some(2), "{}", text(&bad));
    assert!(text(&bad).contains("not a PNG"), "{}", text(&bad));
}

#[test]
fn a_corrupt_png_with_a_valid_header_is_refused() {
    let dir = scratch("corrupt");
    // Keep the PNG signature and IHDR dimensions so `png_size` accepts it, then cut off the rest so
    // `Pixmap::decode_png` fails.
    let mut corrupt = render_png(LOGO, 200, 200).unwrap();
    corrupt.truncate(32);
    assert_eq!(png_size(&corrupt).unwrap(), (200, 200));
    let path = dir.join("corrupt.png");
    fs::write(&path, &corrupt).unwrap();
    let project = dir.join("project");
    let bad = init(&project, &path, "");
    assert_eq!(bad.status.code(), Some(2), "{}", text(&bad));
    let out = text(&bad);
    assert!(!out.contains("not a PNG"), "{out}");
    assert!(out.contains("corrupt.png:"), "{out}");
    assert!(!project.join("brand").exists());
}
