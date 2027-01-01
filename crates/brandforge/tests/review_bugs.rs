//! Regression tests: files stay inside the kit, names with punctuation stay valid, and reports and variants agree
//! with what `build` does.

#![allow(clippy::unwrap_used, reason = "test file")]

use crate::temp_folder::TempFolder;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use brandforge::bootstrap::bootstrap;
use brandforge::build::plan;
use brandforge::check::run_check;
use brandforge::fonts::locate;
use brandforge::load::{load_brand, parse_brand};
use brandforge::migrate::migrate;
use brandforge::report::{check_counts, make_report, to_json};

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
  - {id: mark, form: mark, path: masters/mark.svg}
"##;

const MARK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" role="img" aria-label="Example Co"><title>Example Co</title><rect id="ring" width="16" height="16" fill="#0F766E"/></svg>"##;

const FADE: &str =
    "{duration: 1.0, parts: [{target: \"#ring\", preset: fade, start: 0, duration: 1.0}]}";

fn scratch(name: &str) -> TempFolder {
    TempFolder::new(&format!("bugs-{name}")).unwrap()
}

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A kit in `kit` whose asset list is `assets`, with `masters/mark.svg`.
fn kit_with(kit: &Path, assets: &str) {
    let head = KIT_YAML.split_once("assets:\n").unwrap().0;
    put(&kit.join("brand.yaml"), &format!("{head}assets:\n{assets}"));
    put(&kit.join("masters/mark.svg"), MARK);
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

/// A scratch copy of the sample kit, as `<root>/brand`.
fn sample(name: &str) -> TempFolder {
    let root = scratch(name);
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/sample-kit");
    copy_dir(&golden, &root.join("brand"));
    root
}

fn brandforge(args: &[&str], folder: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_brandforge"))
        .args(args)
        .current_dir(folder)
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

#[cfg(unix)]
#[test]
fn family_update_does_not_write_through_a_link_out_of_the_family() {
    use brandforge::family::plan_update;

    let root = scratch("family");
    let outside = root.join("outside");
    fs::create_dir_all(&outside).unwrap();
    let source = root.join("source");
    let kit = root.join("repo/brand");
    let vendored = kit.join("family");
    fs::create_dir_all(root.join("repo/.git")).unwrap();
    put(&vendored.join("family.yaml"), "schema: 1\n");
    put(
        &kit.join("brand.yaml"),
        "schema: 1\nextends: family/family.yaml\n",
    );

    // A new file below a linked folder, a new folder below it, and a link whose target does not exist.
    std::os::unix::fs::symlink(&outside, vendored.join("linked")).unwrap();
    std::os::unix::fs::symlink(outside.join("absent.svg"), vendored.join("dangling.svg")).unwrap();
    for rel in ["linked/new.svg", "linked/deeper/new.svg", "dangling.svg"] {
        let yaml = format!("schema: 1\nassets:\n  - {{id: mark, form: mark, path: {rel}}}\n");
        put(&source.join("family.yaml"), &yaml);
        put(&source.join(rel), MARK);
        let planned = plan_update(&kit, &source.join("family.yaml"));
        let error = planned
            .err()
            .map(|error| error.to_string())
            .unwrap_or_default();
        assert!(error.contains("link out"), "{rel}: {error:?}");
    }
    let _ = fs::remove_dir_all(root);
}

#[cfg(unix)]
#[test]
fn family_update_refuses_symlink_out_of_source_folder() {
    use brandforge::family::plan_update;

    let root = scratch("family-source-link");
    let outside = root.join("outside");
    put(&outside.join("secret.svg"), MARK);
    let source = root.join("source");
    put(
        &source.join("family.yaml"),
        "schema: 1\nassets:\n  - {id: mark, form: mark, path: linked.svg}\n",
    );
    std::os::unix::fs::symlink(outside.join("secret.svg"), source.join("linked.svg")).unwrap();

    let kit = root.join("repo/brand");
    let vendored = kit.join("family");
    fs::create_dir_all(root.join("repo/.git")).unwrap();
    put(&vendored.join("family.yaml"), "schema: 1\n");
    put(
        &kit.join("brand.yaml"),
        "schema: 1\nextends: family/family.yaml\n",
    );

    let planned = plan_update(&kit, &source.join("family.yaml"));
    let error = planned.unwrap_err().to_string();
    assert!(
        error.contains("is a link out of the family's folder"),
        "{error:?}"
    );
}

#[test]
fn family_update_refuses_a_family_file_outside_the_repository() {
    use brandforge::family::plan_update;

    let root = scratch("family-extends-outside");
    let outside = root.join("outside/family.yaml");
    put(&outside, "schema: 1\n");
    let source = root.join("source/family.yaml");
    put(&source, "schema: 1\nname: {en: Example Co}\n");
    let kit = root.join("repo/brand");
    fs::create_dir_all(root.join("repo/.git")).unwrap();
    put(
        &kit.join("brand.yaml"),
        "schema: 1\nextends: ../../outside/family.yaml\n",
    );

    let error = plan_update(&kit, &source).unwrap_err().to_string();
    assert!(
        error.contains("the family file is outside the repository"),
        "{error:?}"
    );
}

#[test]
fn a_family_path_that_leaves_and_returns_is_not_copied() {
    use brandforge::family::{FamilyInit, init_family};

    let root = scratch("family-parent-path");
    let source = root.join("source/family.yaml");
    // It resolves inside the source folder, but from `brand/family/` it would be written outside it.
    put(
        &source,
        "schema: 1\nassets:\n  - {id: mark, form: mark, path: ../source/escape.svg}\n",
    );
    put(&root.join("source/escape.svg"), MARK);
    let member = root.join("repo");
    fs::create_dir_all(member.join(".git")).unwrap();

    let values = FamilyInit {
        name: "Example App",
        tagline: "Plain tools.",
        letters: None,
        shape: None,
        profile: "project",
        family: &source,
    };
    let error = init_family(&member, false, &values)
        .unwrap_err()
        .to_string();
    assert!(error.contains("cannot be copied with it"), "{error:?}");
    assert!(!member.join("brand/source").exists());
}

#[test]
fn family_refuses_to_copy_a_family_file_that_extends_another() {
    use brandforge::family::{FamilyInit, init_family, plan_update};

    let root = scratch("family-nested");
    let source_dir = root.join("source");
    put(
        &source_dir.join("base.yaml"),
        "schema: 1\nmark: {colour: \"#0B7285\"}\n",
    );
    let source = source_dir.join("child.yaml");
    put(&source, "schema: 1\nextends: base.yaml\n");

    let member = root.join("repo");
    fs::create_dir_all(member.join(".git")).unwrap();
    let values = FamilyInit {
        name: "Example App",
        tagline: "Plain tools.",
        letters: None,
        shape: None,
        profile: "cli",
        family: &source,
    };
    let error = init_family(&member, false, &values)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("a family file that extends another cannot be copied"),
        "{error:?}"
    );
    assert!(!member.join("brand").exists());

    let kit = member.join("brand");
    let vendored = kit.join("family");
    put(&vendored.join("family.yaml"), "schema: 1\n");
    put(
        &kit.join("brand.yaml"),
        "schema: 1\nextends: family/family.yaml\n",
    );
    let error = plan_update(&kit, &source).unwrap_err().to_string();
    assert!(
        error.contains("a family file that extends another cannot be copied"),
        "{error:?}"
    );
}

#[test]
fn build_reads_no_master_outside_the_kit() {
    let root = scratch("outside");
    let kit = root.join("brand");
    put(&root.join("secret.svg"), MARK);
    for assets in [
        "  - {id: mark, form: mark, path: ../secret.svg}\n",
        "  - {id: mark, form: mark, path: masters/mark.svg, dark_path: ../secret.svg}\n",
    ] {
        kit_with(&kit, assets);
        let brand = load_brand(&kit).unwrap();
        let error = plan(&kit, &brand).err().map(|error| error.to_string());
        let error = error.unwrap_or_default();
        assert!(error.contains("leaves the kit"), "{assets}: {error:?}");
    }
    let _ = fs::remove_dir_all(root);
}

#[test]
fn a_relative_kit_keeps_the_leading_parent_steps() {
    // The tests run in the crate's folder, which has a Cargo.toml; `../Cargo.toml` is another, outside the kit `.`.
    let here = Path::new(".");
    assert_eq!(locate(here, "../Cargo.toml", &[]), None);
    assert!(locate(here, "no-such-folder/file.svg", &[]).is_some());
}

#[test]
fn check_from_inside_a_family_kit_finds_the_inherited_files() {
    let root = scratch("inherited");
    fs::create_dir_all(root.join(".git")).unwrap();
    kit_with(
        &root.join("family"),
        "  - {id: mark, form: mark, path: masters/mark.svg}\n",
    );
    let kit = root.join("app/brand");
    put(
        &kit.join("brand.yaml"),
        "schema: 1\nextends: ../../family/brand.yaml\nname: {en: Example App}\n",
    );
    let output = brandforge(&["check", "--json", "."], &kit);
    let out = printed(&output);
    // Contrast rows exist only when the kit loaded, so the assets were looked at.
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(
        report["contrast"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty()),
        "{out}"
    );
    for code in [
        "asset-missing",
        "asset-path",
        "does not exist",
        "leaves the kit",
    ] {
        assert!(!out.contains(code), "{out}");
    }
    let _ = fs::remove_dir_all(root);
}

#[test]
fn a_kit_that_cannot_be_checked_or_built_is_not_clean() {
    let root = scratch("report");
    let kit = root.join("repos/o/app/brand");
    kit_with(&kit, "  - {id: mark, form: mark, path: masters/mark.svg}\n");
    fs::write(kit.join("masters/mark.svg"), [0xFF, 0xFE, 0x00]).unwrap();
    assert!(check_counts(&kit).0 > 0, "check could not run");

    put(
        &root.join("reg/shared/personal.yaml"),
        "repos:\n  - url: https://github.com/o/app\n",
    );
    let items = make_report(&root.join("reg"), Some(&root.join("repos")), &|_| (0, 0)).unwrap();
    let json: serde_json::Value = serde_json::from_str(&to_json(&items, 1).unwrap()).unwrap();
    assert_eq!(json["repos"][0]["kits"][0]["status"], "errors", "{json}");
    assert_eq!(json["summary"]["clean"], 0, "{json}");
    let _ = fs::remove_dir_all(root);
}

/// `init --from-image` with a stand-in `potrace` that writes what the real one does: an XML declaration, a
/// DOCTYPE, sizes in points and a metadata element.
#[cfg(unix)]
#[test]
fn a_potrace_trace_is_used_and_an_awkward_name_stays_valid_xml() {
    use std::os::unix::fs::PermissionsExt;

    use brandforge::raster::render_png;

    const TRACED: &str = r##"<?xml version="1.0" standalone="no"?>
<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 20010904//EN"
 "http://www.w3.org/TR/2001/REC-SVG-20010904/DTD/svg10.dtd">
<svg version="1.0" xmlns="http://www.w3.org/2000/svg"
 width="200.000000pt" height="200.000000pt" viewBox="0 0 200.000000 200.000000"
 preserveAspectRatio="xMidYMid meet">
<metadata>
Created by potrace 1.16
</metadata>
<g transform="translate(0.000000,200.000000) scale(0.100000,-0.100000)"
fill="#000000" stroke="none">
<path d="M1000 1800 L200 200 L1800 200 Z"/>
</g>
</svg>
"##;
    let root = scratch("potrace");
    put(&root.join("traced.svg"), TRACED);
    let logo = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" fill="#FFFFFF"/><circle cx="32" cy="32" r="25" fill="#02859A"/></svg>"##;
    fs::write(root.join("logo.png"), render_png(logo, 200, 200).unwrap()).unwrap();
    let bin = root.join("bin");
    let fake = bin.join("potrace");
    put(
        &fake,
        &format!(
            "#!/bin/sh\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = \"--output\" ]; then out=\"$2\"; fi\n  \
             shift\ndone\ncat '{}' > \"$out\"\n",
            root.join("traced.svg").display()
        ),
    );
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    let made = Command::new(env!("CARGO_BIN_EXE_brandforge"))
        .args(["init", "project", "--from-image", "logo.png", "--name"])
        .arg("Example & \"Co\" <Labs>")
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .current_dir(&root)
        .output()
        .unwrap();
    let out = printed(&made);
    assert!(made.status.success(), "{out}");
    assert!(out.contains("traced with potrace"), "{out}");
    let checked = brandforge(&["check", "project"], &root);
    assert!(checked.status.success(), "{}", printed(&checked));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn init_from_keeps_an_awkward_name_as_text() {
    let root = scratch("name");
    let name = "Example: \"Co\", Labs #1";
    put(
        &root.join("manifest.json"),
        &serde_json::json!({ "name": name }).to_string(),
    );
    bootstrap(&root, &root, false).unwrap();
    let file = root.join("brand/brand.yaml");
    let text = fs::read_to_string(&file).unwrap();
    let brand = parse_brand(&text, Some(&file)).unwrap();
    let brand = serde_json::to_value(&brand).unwrap();
    assert_eq!(brand["name"]["en"], name);
    assert_eq!(brand["name"]["uk"], name);
    assert_eq!(brand["legal"]["owner"], name);
    assert_eq!(brand["voice"]["spellings"], serde_json::json!([name]));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn migrate_keeps_the_description() {
    let kit = scratch("description");
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/migrate");
    let old = fs::read_to_string(data.join("schema-1.brand.yaml")).unwrap();
    let old = old.replacen(
        "schema: 1\n",
        "schema: 1\ndescription: {en: A kit of plain tools., uk: Набір простих інструментів.}\n",
        1,
    );
    put(&kit.join("brand.yaml"), &old);
    let done = migrate(&kit, false).map_err(|error| error.0).unwrap();
    assert!(done.new.contains("A kit of plain tools."), "{}", done.new);
    let _ = fs::remove_dir_all(kit);
}

#[test]
fn a_declared_favicon_asset_with_an_animation_is_written() {
    let root = scratch("favicon");
    for form in ["favicon", "mark"] {
        let kit = root.join(form);
        kit_with(
            &kit,
            &format!(
                "  - {{id: favicon, form: {form}, path: masters/mark.svg, animation: {FADE}}}\n"
            ),
        );
        let brand = load_brand(&kit).unwrap();
        let planned = plan(&kit, &brand).unwrap();
        let favicon = planned.texts.get("generated/favicon.svg");
        assert!(
            favicon.is_some_and(|text| text.contains("prefers-reduced-motion")),
            "{form}: {favicon:?}"
        );
    }
    let _ = fs::remove_dir_all(root);
}

#[test]
fn resolve_prints_the_outlined_lockup() {
    let root = sample("resolve");
    let kit = root.join("brand");
    let file = kit.join("brand.yaml");
    let text = fs::read_to_string(&file).unwrap().replace(
        "assets:\n",
        "assets:\n  - {id: lockup, form: lockup, path: masters/lockup.svg}\n",
    );
    fs::write(&file, text).unwrap();
    put(
        &kit.join("masters/lockup.svg"),
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 48"><text x="0" y="36" font-family="Inter" font-size="32" fill="#10231F">Example</text></svg>"##,
    );
    let out = brandforge(
        &["resolve", "lockup", "120", "light", "--dir", "brand"],
        &root,
    );
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "generated/lockup.svg",
        "{}",
        printed(&out)
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn readme_logo_draws_a_lockup_that_has_only_a_view_box() {
    let root = sample("logo");
    let kit = root.join("brand");
    let file = kit.join("brand.yaml");
    let text = fs::read_to_string(&file).unwrap();
    let start = text.find("  - id: animated\n").unwrap();
    let end = text.find("  - {id: maskable").unwrap();
    let lockup =
        format!("  - {{id: lockup, form: lockup, path: masters/lockup.svg, animation: {FADE}}}\n");
    fs::write(&file, format!("{}{lockup}{}", &text[..start], &text[end..])).unwrap();
    put(
        &kit.join("masters/lockup.svg"),
        "<?xml version=\"1.0\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 200 48\">\
         <rect id=\"ring\" width=\"200\" height=\"48\" fill=\"#0F766E\"/></svg>\n",
    );
    let built = brandforge(&["build", "brand"], &root);
    assert!(built.status.success(), "{}", printed(&built));
    let out = brandforge(&["readme-logo", "brand"], &root);
    assert!(!printed(&out).contains("whole-pixel"), "{}", printed(&out));
    assert!(out.status.success(), "{}", printed(&out));
    let gif = fs::read(kit.join(brandforge::readme_logo::GIF_FILE)).unwrap();
    assert!(gif.starts_with(b"GIF89a"));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn a_kit_with_only_a_small_mark_has_its_favicon_judged() {
    let root = scratch("small-mark");
    kit_with(
        &root,
        "  - {id: small-mark, form: small-mark, path: masters/small.svg}\n",
    );
    put(
        &root.join("masters/small.svg"),
        &MARK.replace("#0F766E", "#FDFDF8"),
    );
    let report = run_check(&root).unwrap();
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.code == "mark-contrast"),
        "{:?}",
        report.findings
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn an_asset_that_takes_a_derived_name_is_refused_when_both_are_written() {
    let kit = scratch("derived-name");
    kit_with(
        &kit,
        &format!(
            "  - {{id: mark, form: mark, path: masters/mark.svg}}\n  \
             - {{id: mark-dark, form: still, path: masters/mark.svg, dark: false, animation: {FADE}}}\n"
        ),
    );
    let brand = load_brand(&kit).unwrap();
    let error = plan(&kit, &brand).err().map(|error| error.to_string());
    assert!(
        error
            .as_deref()
            .is_some_and(|text| text.contains("mark-dark")),
        "{error:?}"
    );
    let _ = fs::remove_dir_all(kit);
}

#[test]
fn a_link_with_a_query_is_escaped_once() {
    assert_eq!(
        brandforge::booktext::markdown("[Search](https://example.com/q?a=1&b=2)"),
        r#"<p><a href="https://example.com/q?a=1&amp;b=2">Search</a></p>"#,
    );
}

#[test]
fn migrate_keeps_empty_voice_and_cvd_blocks() {
    let kit = scratch("empty-blocks");
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/migrate");
    let old = fs::read_to_string(data.join("schema-1.brand.yaml")).unwrap();
    // drop the blocks of the sample, so that the empty ones are the only ones
    let mut inside = false;
    let kept: Vec<&str> = old
        .lines()
        .filter(|line| {
            if !line.starts_with([' ', '-']) {
                inside = line.starts_with("voice:") || line.starts_with("cvd:");
            }
            !inside
        })
        .collect();
    let old = format!("{}\nvoice: {{}}\ncvd: {{}}\n", kept.join("\n"));
    put(&kit.join("brand.yaml"), &old);
    let done = migrate(&kit, true).map_err(|error| error.0).unwrap();
    assert!(done.new.contains("voice:"), "{}", done.new);
    assert!(done.new.contains("cvd:"), "{}", done.new);
    let _ = fs::remove_dir_all(kit);
}

#[test]
fn family_update_refuses_kit_without_extends() {
    use brandforge::family::plan_update;

    let root = scratch("family-no-extends");
    let source = root.join("source/family.yaml");
    put(&source, "schema: 1\n");
    let kit = root.join("repo/brand");
    put(&kit.join("brand.yaml"), "schema: 1\n");

    let error = plan_update(&kit, &source).unwrap_err().to_string();
    assert!(error.contains("the kit has no `extends:`"), "{error:?}");
}

#[test]
fn family_update_refuses_direct_extends_target() {
    use brandforge::family::plan_update;

    let root = scratch("family-direct");
    let source = root.join("repo/family/family.yaml");
    put(&source, "schema: 1\n");
    let kit = root.join("repo/brand");
    fs::create_dir_all(root.join("repo/.git")).unwrap();
    put(
        &kit.join("brand.yaml"),
        "schema: 1\nextends: ../family/family.yaml\n",
    );

    let error = plan_update(&kit, &source).unwrap_err().to_string();
    assert!(error.contains("reads this file directly"), "{error:?}");
}

#[test]
fn check_refuses_an_event_handler_in_a_master() {
    let root = scratch("handler");
    let kit = root.join("brand");
    kit_with(&kit, "  - {id: mark, form: mark, path: masters/mark.svg}\n");
    for handler in [r#" onload="run()""#, r#" data-a=">" onClick='run()'"#] {
        put(
            &kit.join("masters/mark.svg"),
            &MARK.replace(" role=", &format!("{handler} role=")),
        );
        let output = brandforge(&["check", "."], &kit);
        let out = printed(&output);
        assert_eq!(output.status.code(), Some(1), "{handler}: {out}");
        assert!(out.contains("event handler"), "{handler}: {out}");
    }
    let _ = fs::remove_dir_all(root);
}

#[test]
fn a_failed_forced_family_init_restores_the_brand_file() {
    use brandforge::family::{FamilyInit, init_family};

    let root = scratch("family-restore");
    let source = root.join("source/family.yaml");
    put(
        &source,
        "schema: 1\nroles: {primary: {light: nope, dark: nope}}\n",
    );
    let member = root.join("repo");
    fs::create_dir_all(member.join(".git")).unwrap();
    put(&member.join("brand/brand.yaml"), "old\n");

    let values = FamilyInit {
        name: "Example App",
        tagline: "Plain tools.",
        letters: None,
        shape: None,
        profile: "project",
        family: &source,
    };
    assert!(init_family(&member, true, &values).is_err());
    assert_eq!(
        fs::read_to_string(member.join("brand/brand.yaml")).unwrap(),
        "old\n"
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn book_draws_a_kit_without_assets() {
    let root = scratch("no-assets");
    let kit = root.join("brand");
    let head = KIT_YAML.split_once("assets:\n").unwrap().0;
    put(&kit.join("brand.yaml"), &format!("{head}assets: []\n"));
    let output = brandforge(&["book", "."], &kit);
    assert!(output.status.success(), "{}", printed(&output));
    let _ = fs::remove_dir_all(root);
}

/// The picture the book's card of the file `rel` shows in its first tile.
fn card_art(book: &str, rel: &str) -> String {
    let card = book.split_once(&format!("<code>{rel}</code>")).unwrap().1;
    let head = card.split_once(r#"" aria-hidden="true">"#).unwrap().0;
    let class = head.rsplit_once(' ').unwrap().1;
    let rule = format!(r#".{class}{{background-image:url(""#);
    let url = book.split_once(&rule).unwrap().1;
    url.split_once('"').unwrap().0.to_owned()
}

#[test]
fn a_declared_favicon_keeps_its_own_art_in_the_book() {
    let root = scratch("own-favicon");
    let kit = root.join("brand");
    let fonts = "  sans:\n    family: Inter\n    fallback: [system-ui, sans-serif]\n";
    let files = "    files:\n      - {path: fonts/inter.woff2, weight: 400}\n";
    let yaml = KIT_YAML.replace(fonts, &format!("{fonts}{files}")).replace(
        "  - {id: mark, form: mark, path: masters/mark.svg}\n",
        "  - {id: mark, form: mark, path: masters/mark.svg}\n  - {id: favicon, form: favicon, path: masters/fav.svg}\n",
    );
    put(&kit.join("brand.yaml"), &yaml);
    put(&kit.join("masters/mark.svg"), MARK);
    put(
        &kit.join("masters/fav.svg"),
        &MARK.replace(
            r##"<rect id="ring" width="16" height="16" fill="#0F766E"/>"##,
            r##"<text x="4" y="12" font-size="10" fill="#0F766E">e</text>"##,
        ),
    );
    fs::create_dir_all(kit.join("fonts")).unwrap();
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/golden/sample-kit/fonts/inter-regular-subset.woff2"),
        kit.join("fonts/inter.woff2"),
    )
    .unwrap();
    let output = brandforge(&["book", "."], &kit);
    assert!(output.status.success(), "{}", printed(&output));
    let book = fs::read_to_string(kit.join("generated/brand-book.html")).unwrap();
    assert_eq!(
        card_art(&book, "generated/favicon.svg"),
        card_art(&book, "masters/fav.svg")
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn an_animated_asset_has_one_card() {
    let root = scratch("one-card");
    let kit = root.join("brand");
    kit_with(
        &kit,
        &format!("  - {{id: mark, form: mark, path: masters/mark.svg, animation: {FADE}}}\n"),
    );
    let output = brandforge(&["book", "."], &kit);
    assert!(output.status.success(), "{}", printed(&output));
    let book = fs::read_to_string(kit.join("generated/brand-book.html")).unwrap();
    assert!(book.contains("<code>masters/mark.svg</code>"));
    assert!(!book.contains("<code>generated/mark.svg</code>"));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn the_default_licence_is_checked_when_every_asset_overrides_it() {
    let root = scratch("default-licence");
    let kit = root.join("brand");
    kit_with(&kit, "  - {id: mark, form: mark, path: masters/mark.svg}\n");
    let file = kit.join("brand.yaml");
    let yaml = fs::read_to_string(&file).unwrap();
    put(
        &file,
        &format!(
            "{yaml}legal:\n  owner: Example Co\n  artwork_license: LicenseRef-Example\n  assets:\n    mark: {{artwork_license: CC-BY-4.0}}\n"
        ),
    );
    let output = brandforge(&["check", "."], &kit);
    let out = printed(&output);
    assert!(out.contains("licence-text-missing"), "{out}");
    let _ = fs::remove_dir_all(root);
}
