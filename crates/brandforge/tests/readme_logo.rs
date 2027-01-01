//! `brandforge readme-logo` on a copy of the synthetic sample kit: the files, the checks, the registry rewrite.
#![allow(clippy::unwrap_used, reason = "test file")]

use crate::temp_folder::TempFolder;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::Command;

use brandforge::model::Theme;
use brandforge::raster::png_size;
use brandforge::readme_logo::{self, fixed_scheme, raw_base, rewrite};

type TestResult = Result<(), Box<dyn Error>>;

fn copy_dir(from: &Path, to: &Path) -> TestResult {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// `<folder>/brand`, a copy of the sample kit.
fn sample(test: &str) -> Result<TempFolder, Box<dyn Error>> {
    let root = TempFolder::new(&format!("logo-{test}"))?;
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/sample-kit");
    copy_dir(&source, &root.join("brand"))?;
    Ok(root)
}

fn run(args: &[&str]) -> Result<(i32, String, String), Box<dyn Error>> {
    let done = Command::new(env!("CARGO_BIN_EXE_brandforge"))
        .args(args)
        .output()?;
    Ok((
        done.status.code().ok_or("signal")?,
        String::from_utf8(done.stdout)?,
        String::from_utf8(done.stderr)?,
    ))
}

#[test]
fn writes_the_set_once_and_pins_it() -> TestResult {
    let root = sample("set")?;
    let dir = root.to_str().ok_or("path")?;
    let (code, out, _) = run(&["readme-logo", dir])?;
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("no GIF"), "the sample draws and spins: {out}");

    // Fades only, which `resvg` can draw frame by frame.
    let file = root.join("brand/brand.yaml");
    let text = fs::read_to_string(&file)?;
    let parts = text.find("      parts:\n").ok_or("parts")?;
    let after = text.find("  - {id: maskable").ok_or("maskable")?;
    let faded = "      parts:\n        - {target: \"#ring\", preset: fade, start: 0, duration: 1.0}\n        \
                 - {target: \"#blades\", preset: fade, start: 1.0, duration: 1.0}\n";
    fs::write(
        &file,
        format!("{}{faded}{}", &text[..parts], &text[after..]),
    )?;
    assert_eq!(run(&["build", dir])?.0, 0);
    let (code, out, err) = run(&["readme-logo", dir])?;
    assert_eq!((code, err.as_str()), (0, ""), "{out}");

    let kit = root.join("brand");
    for rel in [readme_logo::ANIMATED_FILE, readme_logo::ANIMATED_DARK_FILE] {
        let svg = fs::read_to_string(kit.join(rel))?;
        assert!(svg.contains("prefers-reduced-motion"), "{rel}");
        assert!(!svg.contains("<script"), "{rel}");
        assert!(!svg.contains("prefers-color-scheme"), "{rel}");
    }
    let gif = fs::read(kit.join(readme_logo::GIF_FILE))?;
    assert!(gif.starts_with(b"GIF89a") && gif.len() <= readme_logo::RASTER_BUDGET);

    let snippet = fs::read_to_string(kit.join(readme_logo::SNIPPET_FILE))?;
    let width: u32 = snippet
        .split_once("width=\"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .ok_or("width")?
        .0
        .parse()?;
    let png = fs::read(kit.join(readme_logo::FALLBACK_FILE))?;
    assert_eq!(png_size(&png)?.0, 2 * width, "a 2x PNG");
    assert!(
        snippet.contains("(prefers-color-scheme: dark)\" srcset=\"brand/generated/banner-dark.svg")
    );
    assert!(
        snippet.contains("(prefers-color-scheme: light)\" srcset=\"brand/generated/banner.svg")
    );
    assert!(snippet.contains("src=\"brand/readme-logo/logo-fallback-2x.png\""));

    let (code, out, _) = run(&["readme-logo", dir, "--check"])?;
    assert_eq!(code, 0, "{out}");

    let (code, out, err) = run(&[
        "readme-logo",
        dir,
        "--repo",
        "example/app",
        "--tag",
        "v1.2.3",
    ])?;
    assert_eq!((code, err.as_str()), (0, ""));
    let base = "https://raw.githubusercontent.com/example/app/v1.2.3/brand/";
    assert_eq!(out.matches(base).count(), 3, "{out}");

    fs::write(kit.join(readme_logo::ANIMATED_FILE), "old")?;
    let (code, out, _) = run(&["readme-logo", dir, "--check"])?;
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("stale readme-logo/logo-animated.svg"), "{out}");
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn a_missing_build_and_low_contrast_fail() -> TestResult {
    let root = sample("fail")?;
    fs::remove_dir_all(root.join("brand/generated"))?;
    let dir = root.to_str().ok_or("path")?;
    let (code, _, err) = run(&["readme-logo", dir])?;
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("run `brandforge build` first"), "{err}");

    // The banner text is the `ink` role (else the first text pair's fg): make it white on white.
    let file = root.join("brand/brand.yaml");
    let brand = brandforge::load::parse_brand(&fs::read_to_string(&file)?, Some(&file))?;
    let role = brandforge::banner::text_role(&brand).ok_or("role")?;
    let light = &brand.roles.get(role).ok_or("role")?.light;
    fs::write(&file, fs::read_to_string(&file)?.replace(light, "#FFFFFF"))?;
    let (code, _, err) = run(&["readme-logo", dir])?;
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("contrast"), "{err}");
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn an_event_handler_in_the_mark_fails() -> TestResult {
    let root = sample("handler")?;
    let dir = root.to_str().ok_or("path")?;
    let mark = root.join("brand/masters/mark.svg");
    let text = fs::read_to_string(&mark)?;
    fs::write(
        &mark,
        text.replacen("<circle ", "<circle onload=\"alert(1)\" ", 1),
    )?;
    // `build` takes it: `readme-logo` is the check that stops it.
    assert_eq!(run(&["build", dir])?.0, 0);
    let (code, _, err) = run(&["readme-logo", dir])?;
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("an event handler attribute"), "{err}");
    let pinned = [
        "readme-logo",
        dir,
        "--repo",
        "example/app",
        "--tag",
        "v1.0.0",
    ];
    let (code, out, err) = run(&pinned)?;
    assert_eq!((code, out.as_str()), (1, ""), "{err}");
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn a_scheme_is_fixed() {
    let svg = "<style>a{x:1}@media (prefers-color-scheme: dark){.t{fill:#fff}.a{fill:#000}}b{y:2}</style>";
    assert_eq!(
        fixed_scheme(svg, Theme::Light),
        "<style>a{x:1}b{y:2}</style>"
    );
    assert_eq!(
        fixed_scheme(svg, Theme::Dark),
        "<style>a{x:1}.t{fill:#fff}.a{fill:#000}b{y:2}</style>"
    );
}

#[test]
fn only_relative_images_are_pinned() -> TestResult {
    let base = raw_base("example/app", "v1.0.0")?;
    let text = "![a](brand/a.svg) [link](docs/x.md) ![b](https://example.org/b.png)\n\
                <source srcset=\"../c.svg 2x, /d.svg 1x\"><img src='e.png'>\n\
                ```html\n<img src=\"kept.png\">\n```\n";
    let got = rewrite(text, &base, Path::new("crates/x"))?;
    assert_eq!(
        got,
        format!(
            "![a]({base}crates/x/brand/a.svg) [link](docs/x.md) ![b](https://example.org/b.png)\n\
             <source srcset=\"{base}crates/c.svg 2x, {base}d.svg 1x\"><img src='{base}crates/x/e.png'>\n\
             ```html\n<img src=\"kept.png\">\n```\n"
        )
    );
    assert!(rewrite("![a](../a.png)", &base, Path::new("")).is_err());
    for tag in ["main", "HEAD", "a/b", ".."] {
        assert!(raw_base("example/app", tag).is_err(), "{tag}");
    }
    assert!(raw_base("example", "v1").is_err());
    Ok(())
}

#[test]
fn unguarded_animated_master_fails_reduced_motion_check() -> TestResult {
    let root = sample("unguarded")?;
    let dir = root.to_str().ok_or("path")?;
    // Without its `animation:` block the animated asset gets no generated reduced-motion rule.
    let file = root.join("brand/brand.yaml");
    let text = fs::read_to_string(&file)?;
    let from = text.find("    animation:\n").ok_or("animation")?;
    let to = text.find("  - {id: maskable").ok_or("maskable")?;
    fs::write(&file, format!("{}{}", &text[..from], &text[to..]))?;
    assert_eq!(run(&["build", dir])?.0, 0);
    let (code, out, err) = run(&["readme-logo", dir])?;
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        err.contains("logo-animated.svg: no reduced-motion rule"),
        "{err}"
    );
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn rewrite_refuses_file_outside_kit_repository() -> TestResult {
    let root = sample("outside")?;
    fs::create_dir_all(root.join(".git"))?;
    let other = TempFolder::new("logo-outside-file")?;
    let readme = other.join("README.md");
    fs::write(&readme, "![logo](logo.svg)\n")?;
    let (code, out, err) = run(&[
        "readme-logo",
        root.to_str().ok_or("path")?,
        "--repo",
        "example/app",
        "--tag",
        "v1.2.3",
        "--rewrite",
        readme.to_str().ok_or("path")?,
    ])?;
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("is not in the kit's repository"), "{err}");
    fs::remove_dir_all(root)?;
    fs::remove_dir_all(other)?;
    Ok(())
}

#[test]
fn a_master_over_the_byte_budget_is_a_problem() -> TestResult {
    let root = sample("budget")?;
    let dir = root.to_str().ok_or("path")?;
    for name in ["mark.svg", "small-mark.svg", "animated.svg"] {
        let file = root.join("brand/masters").join(name);
        let text = fs::read_to_string(&file)?;
        let long = format!("<path d=\"M0 0{}\"/></svg>", "L1 1".repeat(40_000));
        fs::write(&file, text.replace("</svg>", &long))?;
    }
    assert_eq!(run(&["build", dir])?.0, 0);
    let (code, out, err) = run(&["readme-logo", dir])?;
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("over the 100000 budget"), "{err}");
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn the_dark_logo_recolours_animation_colours() -> TestResult {
    let root = sample("keyframe-colours")?;
    let dir = root.to_str().ok_or("path")?;
    let file = root.join("brand/brand.yaml");
    let text = fs::read_to_string(&file)?;
    let part = "        - {target: \"#ring\",";
    let colour = "        - {target: \"#hub\", preset: colour, from_colour: \"#B45309\", to_colour: \"#0F766E\", start: 0, duration: 1.0}\n";
    assert!(text.contains(part));
    fs::write(&file, text.replacen(part, &format!("{colour}{part}"), 1))?;
    assert_eq!(run(&["build", dir])?.0, 0);
    let (code, out, err) = run(&["readme-logo", dir])?;
    assert_eq!(code, 0, "{out}{err}");
    let dark = fs::read_to_string(root.join("brand/readme-logo/logo-animated-dark.svg"))?;
    assert!(dark.contains("@keyframes"), "{dark}");
    assert!(!dark.to_uppercase().contains("#B45309"), "{dark}");
    fs::remove_dir_all(root)?;
    Ok(())
}
