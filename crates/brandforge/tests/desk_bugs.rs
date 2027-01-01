//! Regression tests of the desk findings in the animation, the README logo, the dark theme and the kit drafts.

#![allow(clippy::unwrap_used, reason = "test file")]

use crate::temp_folder::TempFolder;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use brandforge::animation;
use brandforge::bootstrap::bootstrap;
use brandforge::build::build;
use brandforge::load::{load_brand, parse_brand};
use brandforge::model::{Animation, Form};
use brandforge::preview::render_preview;
use brandforge::readme_logo::{self, LogoSet};

const KIT_YAML: &str = r##"schema: 1
languages:
  - {code: en, label: EN, name: English}
default_language: en
name: {en: Example Co}
tagline: {en: Plain tools.}
mission: {en: Make plain tools.}
vision: {en: Plain tools everywhere.}
roles:
  paper: {light: "#FFFFFF", dark: "#0B1F1E"}
  ink: {light: "#10231F", dark: "#E6F0EE"}
  primary: {light: "#0F766E", dark: "#5EEAD4"}
pairs:
  - {fg: ink, bg: paper, kind: text, level: aa}
fonts:
  sans:
    family: Inter
    fallback: [system-ui, sans-serif]
assets:
"##;

const PLAIN_ASSET: &str = "  - {id: mark, form: mark, path: masters/mark.svg}\n";

const MARK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" role="img" aria-label="Example Co"><title>Example Co</title><rect id="ring" width="16" height="16" fill="#0F766E"/></svg>"##;

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A kit in `kit` with this brand text and `masters/mark.svg`.
fn kit(kit: &Path, yaml: &str, mark: &str) {
    put(&kit.join("brand.yaml"), yaml);
    put(&kit.join("masters/mark.svg"), mark);
}

fn scratch(name: &str) -> TempFolder {
    TempFolder::new(&format!("desk-{name}")).unwrap()
}

/// Build the kit, then plan its README logo set.
fn logo_set(dir: &Path) -> LogoSet {
    let brand = load_brand(dir).unwrap();
    build(dir, &brand, false, true).unwrap();
    readme_logo::plan(dir, &brand).unwrap()
}

fn text_of<'a>(set: &'a LogoSet, rel: &str) -> &'a str {
    let found = set.files.iter().find(|(path, _)| *path == rel);
    std::str::from_utf8(&found.unwrap().1).unwrap()
}

#[test]
fn two_parts_on_one_selector_share_one_animation_rule() {
    let spec: Animation = serde_json::from_value(serde_json::json!({
        "duration": 2.0,
        "replay": ["hover"],
        "parts": [
            {"target": "#ring", "preset": "fade", "start": 0, "duration": 1.0},
            {"target": "#ring", "preset": "pulse", "start": 1.0, "duration": 1.0},
        ],
    }))
    .unwrap();
    assert!(!spec.uses_timeline());
    let css = animation::css(&spec, MARK);
    // The plain rule, and the replay copy (`svg:hover #ring`).
    let rules: Vec<&str> = css.split("#ring{animation:").skip(1).collect();
    assert_eq!(rules.len(), 2, "{css}");
    for rule in rules {
        let list = rule.split_once('}').unwrap().0;
        assert_eq!(
            list.split(',').filter(|i| i.contains("both")).count(),
            2,
            "{css}"
        );
    }
}

#[test]
fn a_light_kit_that_uses_mark_ids_for_other_forms_still_loads() {
    let root = scratch("ids");
    put(
        &root.join("brand.yaml"),
        "schema: 1\nprofile: cli\nname: example-lint\ntagline: Finds mistakes.\nmark: {colour: \"#0B7285\"}\n\
         assets:\n  - {id: mark, form: still, path: masters/mark.svg}\n  \
         - {id: small-mark, form: still, path: masters/mark.svg}\n  \
         - {id: wordmark, form: still, path: masters/mark.svg}\n",
    );
    put(&root.join("masters/mark.svg"), MARK);
    let brand = load_brand(&root).unwrap();
    for (id, form) in [
        ("drawn-mark", Form::Mark),
        ("drawn-small-mark", Form::SmallMark),
        ("drawn-wordmark", Form::Lockup),
    ] {
        assert!(
            brand.assets.iter().any(|a| a.id == id && a.form == form),
            "{id}"
        );
    }
}

#[test]
fn a_theme_colour_that_is_no_hex_leaves_the_next_source_its_turn() {
    let root = scratch("theme");
    let source = root.join("app");
    put(&source.join("manifest.json"), r#"{"theme_color": "teal"}"#);
    put(
        &source.join("index.html"),
        r##"<meta name="theme-color" content="#123456">"##,
    );
    let guess = bootstrap(&source, &root.join("out"), false).unwrap();
    assert!(
        guess
            .notes
            .iter()
            .any(|n| n.contains("index.html theme-color")),
        "{:?}",
        guess.notes
    );
    let yaml = fs::read_to_string(root.join("out/brand/brand.yaml")).unwrap();
    assert!(yaml.contains("#123456"), "{yaml}");
}

#[test]
fn readme_snippets_name_the_kit_from_the_repository_root() {
    let root = scratch("nested");
    fs::create_dir_all(root.join(".git")).unwrap();
    let dir = root.join("pkg/brand");
    kit(&dir, &format!("{KIT_YAML}{PLAIN_ASSET}"), MARK);
    let set = logo_set(&dir);
    let snippet = text_of(&set, readme_logo::SNIPPET_FILE);
    assert!(
        snippet.contains("srcset=\"pkg/brand/generated/banner.svg"),
        "{snippet}"
    );
}

#[test]
fn a_pinned_snippet_of_a_nested_kit_starts_at_the_repository_root() {
    let root = scratch("pinned");
    fs::create_dir_all(root.join(".git")).unwrap();
    let dir = root.join("pkg/brand");
    kit(&dir, &format!("{KIT_YAML}{PLAIN_ASSET}"), MARK);
    put(
        &root.join("README.md"),
        "![logo](pkg/brand/masters/mark.svg)\n",
    );
    logo_set(&dir);
    let done = std::process::Command::new(env!("CARGO_BIN_EXE_brandforge"))
        .arg("readme-logo")
        .arg(&dir)
        .args(["--repo", "example/app", "--tag", "v1.0.0", "--rewrite"])
        .arg(root.join("README.md"))
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&done.stdout);
    assert!(
        out.contains("/v1.0.0/pkg/brand/masters/mark.svg"),
        "{out}{}",
        String::from_utf8_lossy(&done.stderr)
    );
}

#[test]
fn the_dark_logo_maps_the_colours_outside_the_masters_own_dark_block() {
    let root = scratch("dark-block");
    let mark = MARK.replace(
        "</title>",
        "</title><style>@media (prefers-color-scheme: dark){.t{fill:#FFFFFF}}</style>",
    );
    let asset = "  - id: mark\n    form: mark\n    path: masters/mark.svg\n    animation: {duration: 1.0, parts: \
                 [{target: \"#ring\", preset: fade, start: 0, duration: 1.0}]}\n";
    kit(&root, &format!("{KIT_YAML}{asset}"), &mark);
    let set = logo_set(&root);
    let dark = text_of(&set, readme_logo::ANIMATED_DARK_FILE);
    assert!(dark.contains("#5EEAD4"), "{dark}");
    assert!(!dark.contains("#0F766E"), "{dark}");
}

#[test]
fn text_that_is_not_drawn_has_no_contrast_to_fail() {
    let root = scratch("no-font");
    let yaml =
        format!("{KIT_YAML}{PLAIN_ASSET}").replace("light: \"#10231F\"", "light: \"#FEFEFE\"");
    kit(&root, &yaml, MARK);
    let set = logo_set(&root);
    assert!(
        !set.problems.iter().any(|p| p.contains("contrast")),
        "{:?}",
        set.problems
    );
}

#[test]
fn the_page_header_keeps_a_logo_without_a_dark_version() {
    for (name, asset) in [
        (
            "dark-false",
            "  - {id: mark, form: mark, path: masters/mark.svg, dark: false}\n",
        ),
        (
            "mono",
            "  - {id: mark, form: mono, path: masters/mark.svg}\n",
        ),
    ] {
        let root = scratch(name);
        kit(&root, &format!("{KIT_YAML}{asset}"), MARK);
        let brand = load_brand(&root).unwrap();
        let page = render_preview(&root, &brand).unwrap();
        let source = |class: &str| {
            let tag = format!("<img class=\"{class}\" src=\"");
            page.split_once(&tag)
                .unwrap()
                .1
                .split_once('"')
                .unwrap()
                .0
                .to_owned()
        };
        assert_eq!(source("on-light"), source("on-dark"), "{name}");
    }
}

#[test]
fn current_colour_in_any_case_is_painted_in_the_action_icons() {
    let brand = parse_brand(&format!("{KIT_YAML}{PLAIN_ASSET}"), None).unwrap();
    let mark = MARK.replace("fill=\"#0F766E\"", "fill=\"CurrentColor\"");
    let masters = BTreeMap::from([("mark".to_owned(), mark)]);
    let jobs = brandforge::extension::jobs(&brand, &masters).unwrap();
    let action = jobs
        .iter()
        .find(|j| j.path.ends_with("action-16.png"))
        .unwrap();
    assert!(action.svg.contains("fill=\"#0F766E\""), "{}", action.svg);
}
