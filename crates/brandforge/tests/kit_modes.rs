//! Kit modes: a named profile, family members of a light kit, marks that look the same, installed copies and the
//! upgrade from light to full.

#![allow(clippy::unwrap_used, reason = "test file")]

use crate::temp_folder::TempFolder;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use brandforge::check::run_check;
use brandforge::report::{collisions, make_report, to_text};

const LIGHT: &str = "schema: 1\nprofile: cli\nname: example-lint\ntagline: Finds mistakes in example files.\n\
                     mark: {colour: \"#0B7285\"}\n";
const FAMILY: &str = "schema: 1\nmark: {colour: \"#0B7285\"}\n\
                      legal: {owner: Example Co, artwork_license: CC-BY-4.0}\n";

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

fn ok(args: &[&str]) -> String {
    let output = brandforge(args);
    assert!(output.status.success(), "{args:?}: {}", printed(&output));
    printed(&output)
}

/// An empty repository of this test.
fn repo(name: &str) -> TempFolder {
    let root = TempFolder::new(&format!("modes-{name}")).unwrap();
    fs::create_dir_all(root.join(".git")).unwrap();
    root
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

fn codes(kit: &Path) -> Vec<String> {
    run_check(kit)
        .unwrap()
        .findings
        .into_iter()
        .map(|finding| finding.code)
        .collect()
}

fn text(path: &Path) -> &str {
    path.to_str().unwrap()
}

#[test]
fn a_kit_without_a_profile_is_warned_about() {
    let root = repo("profile");
    write(&root.join("brand/brand.yaml"), LIGHT);
    ok(&["build", text(&root)]);
    assert!(!codes(&root.join("brand")).contains(&"profile-missing".to_owned()));
    write(
        &root.join("brand/brand.yaml"),
        &LIGHT.replace("profile: cli\n", ""),
    );
    assert!(codes(&root.join("brand")).contains(&"profile-missing".to_owned()));
}

#[test]
fn a_family_member_has_only_its_own_and_passes_strict() {
    let family = repo("family-source");
    write(&family.join("brand/brand.yaml"), FAMILY);
    let member = repo("family-member");
    let source = family.join("brand/brand.yaml");
    ok(&[
        "init",
        text(&member),
        "--light",
        "--family",
        text(&source),
        "--name",
        "example-lib",
        "--tagline",
        "Reads example files.",
        "--letters",
        "XL",
        "--shape",
        "hexagon",
        "--profile",
        "library",
    ]);
    let own = read(&member.join("brand/brand.yaml"));
    assert!(own.contains("extends: \"family/brand.yaml\""), "{own}");
    assert!(!own.contains("colour:"), "{own}");
    ok(&["build", text(&member)]);
    ok(&["check", "--strict", text(&member)]);

    write(&source, &FAMILY.replace("#0B7285", "#7C3AED"));
    let copy = member.join("brand/family/brand.yaml");
    let shown = ok(&[
        "family-update",
        text(&member),
        "--from",
        text(&source),
        "--dry-run",
    ]);
    assert!(shown.contains("+mark: {colour: \"#7C3AED\"}"), "{shown}");
    assert_eq!(read(&copy), FAMILY, "a dry run writes nothing");
    ok(&["family-update", text(&member), "--from", text(&source)]);
    assert!(read(&copy).contains("#7C3AED"));
    let again = ok(&["family-update", text(&member), "--from", text(&source)]);
    assert!(again.contains("current"), "{again}");
}

#[test]
fn a_family_file_of_the_repository_is_named_not_copied() {
    let root = repo("family-inside");
    write(&root.join("family/brand.yaml"), FAMILY);
    ok(&[
        "init",
        text(&root.join("tool")),
        "--light",
        "--family",
        text(&root.join("family/brand.yaml")),
        "--name",
        "example-tool",
        "--tagline",
        "Sorts example files.",
    ]);
    let own = read(&root.join("tool/brand/brand.yaml"));
    assert!(
        own.contains("extends: \"../../family/brand.yaml\""),
        "{own}"
    );
    assert!(!root.join("tool/brand/family").exists());
}

#[test]
fn the_report_names_marks_that_look_the_same() {
    let root = repo("twins");
    let kits = [
        ("example-lint", "#0B7285"),
        ("example-link", "#0C7A8D"),
        ("example-load", "#7C3AED"),
    ];
    let mut registry = "repos:\n".to_owned();
    for (name, colour) in kits {
        registry = registry + "  - {url: \"https://example.com/o/" + name + ".git\"}\n";
        write(
            &root.join(format!("repos/o/{name}/brand/brand.yaml")),
            &format!(
                "schema: 1\nprofile: cli\nname: {name}\ntagline: Does example things.\n\
                 mark: {{colour: \"{colour}\", letters: EL, shape: circle}}\n"
            ),
        );
    }
    write(&root.join("registry/personal.yaml"), &registry);
    let items = make_report(&root.join("registry"), Some(&root.join("repos")), &|_| {
        (0, 0)
    })
    .unwrap();
    let found = collisions(&items);
    assert_eq!(found.len(), 1, "{found:?}");
    let twins: Vec<&str> = found[0]
        .marks
        .iter()
        .map(|mark| mark.repo.as_str())
        .collect();
    assert_eq!(twins, ["o/example-lint", "o/example-link"]);
    assert!(found[0].suggestion.contains("shape:"));
    assert!(to_text(&items).contains("marks that look the same (EL, circle)"));
}

#[test]
fn installed_copies_are_written_and_compared() {
    let root = repo("install");
    let kit = format!(
        "{LIGHT}install:\n  - {{from: favicon.svg, to: docs/favicon.svg}}\n  \
         - {{from: readme-header.md, to: README.md}}\n"
    );
    write(&root.join("brand/brand.yaml"), &kit);
    let readme = root.join("README.md");
    write(&readme, "# Example\n");
    let refused = brandforge(&["build", text(&root), "--install"]);
    assert_eq!(refused.status.code(), Some(1), "{}", printed(&refused));
    assert!(printed(&refused).contains("brandforge:begin"));

    write(
        &readme,
        "<!-- brandforge:begin -->\n<!-- brandforge:end -->\n\nMine.\n",
    );
    ok(&["build", text(&root), "--install"]);
    let icon = root.join("docs/favicon.svg");
    assert_eq!(read(&icon), read(&root.join("brand/generated/favicon.svg")));
    let page = read(&readme);
    assert!(
        page.contains("banner") && page.ends_with("Mine.\n"),
        "{page}"
    );
    ok(&["build", text(&root), "--check"]);

    write(&readme, &page.replace("Mine.", "Still mine."));
    ok(&["build", text(&root), "--check"]);
    write(&icon, "<svg/>");
    let stale = brandforge(&["build", text(&root), "--check"]);
    assert_eq!(stale.status.code(), Some(1));
    assert!(printed(&stale).contains("stale copy docs/favicon.svg"));

    write(
        &root.join("brand/brand.yaml"),
        &format!("{LIGHT}install:\n  - {{from: favicon.svg, to: ../outside.svg}}\n"),
    );
    let outside = brandforge(&["build", text(&root), "--install"]);
    assert_eq!(outside.status.code(), Some(1), "{}", printed(&outside));
}

#[cfg(unix)]
#[test]
fn install_refuses_symlink_destination() {
    let parent = TempFolder::new("modes-install-symlink").unwrap();
    let root = parent.join("repo");
    fs::create_dir_all(root.join(".git")).unwrap();
    let target = parent.join("outside.svg");
    write(&target, "untouched");
    write(
        &root.join("brand/brand.yaml"),
        &format!("{LIGHT}install:\n  - {{from: favicon.svg, to: docs/favicon.svg}}\n"),
    );
    fs::create_dir_all(root.join("docs")).unwrap();
    std::os::unix::fs::symlink(&target, root.join("docs/favicon.svg")).unwrap();

    let output = brandforge(&["build", text(&root), "--install"]);
    assert_eq!(output.status.code(), Some(1), "{}", printed(&output));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("is a link; name the file itself"),
        "stderr: {stderr}"
    );
    assert_eq!(read(&target), "untouched");
}

#[cfg(unix)]
#[test]
fn install_refuses_directory_symlink_escaping_repo() {
    let parent = TempFolder::new("modes-install-dir-symlink").unwrap();
    let root = parent.join("repo");
    let outside = parent.join("outside");
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::create_dir_all(&outside).unwrap();
    write(
        &root.join("brand/brand.yaml"),
        &format!("{LIGHT}install:\n  - {{from: favicon.svg, to: docs/favicon.svg}}\n"),
    );
    std::os::unix::fs::symlink(&outside, root.join("docs")).unwrap();

    let output = brandforge(&["build", text(&root), "--install"]);
    assert_eq!(output.status.code(), Some(1), "{}", printed(&output));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("leads out of the repository"),
        "stderr: {stderr}"
    );
    assert!(!outside.join("favicon.svg").exists());
}

#[test]
fn install_refuses_parent_traversal_in_from() {
    let root = repo("install-from-parent");
    write(
        &root.join("brand/brand.yaml"),
        &format!("{LIGHT}install:\n  - {{from: ../brand.yaml, to: docs/copy.yaml}}\n"),
    );
    let output = brandforge(&["build", text(&root), "--install"]);
    assert_eq!(output.status.code(), Some(1), "{}", printed(&output));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("without `..`"), "stderr: {stderr}");
    assert!(!root.join("docs/copy.yaml").exists());
}

#[test]
fn install_refuses_destination_in_generated_dir() {
    let root = repo("install-in-generated");
    write(
        &root.join("brand/brand.yaml"),
        &format!("{LIGHT}install:\n  - {{from: favicon.svg, to: brand/generated/copy.svg}}\n"),
    );
    let output = brandforge(&["build", text(&root), "--install"]);
    assert_eq!(output.status.code(), Some(1), "{}", printed(&output));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("is in the output directory"),
        "stderr: {stderr}"
    );
    assert!(!root.join("brand/generated/copy.svg").exists());
}

#[test]
fn install_refuses_missing_generated_source() {
    let root = repo("install-missing-from");
    write(
        &root.join("brand/brand.yaml"),
        &format!("{LIGHT}install:\n  - {{from: missing.svg, to: docs/missing.svg}}\n"),
    );
    let output = brandforge(&["build", text(&root), "--install"]);
    assert_eq!(output.status.code(), Some(1), "{}", printed(&output));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("install: generated/missing.svg:"),
        "stderr: {stderr}"
    );
    assert!(!root.join("docs/missing.svg").exists());
}

#[test]
fn an_upgraded_light_kit_looks_the_same() {
    let root = repo("upgrade");
    let kit = root.join("brand");
    write(&kit.join("brand.yaml"), LIGHT);
    ok(&["build", text(&root)]);
    let drawn = |name: &str| read(&kit.join("generated").join(name));
    let names = [
        "mark-dark.svg",
        "favicon.svg",
        "wordmark-dark.svg",
        "banner.svg",
        "banner-dark.svg",
    ];
    let before: Vec<String> = names.iter().map(|name| drawn(name)).collect();
    let mark = drawn("mark.svg");

    ok(&["upgrade", text(&root), "--dry-run"]);
    assert_eq!(read(&kit.join("brand.yaml")), LIGHT);
    assert!(!kit.join("masters").exists());

    ok(&["upgrade", text(&root)]);
    let full = read(&kit.join("brand.yaml"));
    assert!(!full.contains("\nmark:"), "{full}");
    assert_eq!(read(&kit.join("masters/mark.svg")), mark);
    ok(&["build", text(&root)]);
    for (name, before) in names.iter().zip(before) {
        assert_eq!(drawn(name), before, "{name} changed");
    }
    assert_eq!(codes(&kit), ["licence-missing"]);
    let again = brandforge(&["upgrade", text(&root)]);
    assert_eq!(again.status.code(), Some(1), "{}", printed(&again));
}

#[test]
fn upgrade_refuses_to_overwrite_an_existing_master() {
    let root = repo("upgrade-existing-master");
    let kit = root.join("brand");
    write(&kit.join("brand.yaml"), LIGHT);
    let hand_drawn = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"/>"#;
    write(&kit.join("masters/mark.svg"), hand_drawn);

    let output = brandforge(&["upgrade", text(&root)]);
    assert_eq!(output.status.code(), Some(1), "{}", printed(&output));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("a different file is there; move it away first"),
        "stderr: {stderr}"
    );
    assert_eq!(read(&kit.join("masters/mark.svg")), hand_drawn);
    assert_eq!(read(&kit.join("brand.yaml")), LIGHT);
}

#[test]
fn a_tool_draws_its_mark_once_and_keeps_the_still_one() {
    let root = repo("motion");
    let kit = root.join("brand");
    let generated = kit.join("generated");
    write(&kit.join("brand.yaml"), LIGHT);
    ok(&["build", text(&root)]);
    for name in [
        "mark-animated.svg",
        "banner-animated.svg",
        "banner-animated-dark.svg",
    ] {
        let svg = read(&generated.join(name));
        assert!(
            svg.contains("prefers-reduced-motion:no-preference"),
            "{name}: {svg}"
        );
        assert!(!svg.contains("infinite"), "{name}");
    }
    for name in ["mark.svg", "favicon.svg", "banner.svg"] {
        assert!(
            !read(&generated.join(name)).contains("@keyframes"),
            "{name}"
        );
    }
    let header = read(&generated.join("readme-header.md"));
    assert!(header.contains("banner-animated.svg"), "{header}");
    assert!(header.contains("banner-animated-dark.svg"), "{header}");
    ok(&["build", text(&root), "--check"]);

    write(
        &kit.join("brand.yaml"),
        &LIGHT.replace("#0B7285\"", "#0B7285\", motion: none"),
    );
    ok(&["build", text(&root)]);
    assert!(!generated.join("mark-animated.svg").exists());
    assert!(!read(&generated.join("readme-header.md")).contains("animated"));
}

#[test]
fn the_options_page_is_one_offline_file() {
    let root = repo("options");
    let args = [
        "init",
        text(&root),
        "--light",
        "--preview",
        "--name",
        "example-lint",
        "--tagline",
        "Finds mistakes in example files.",
    ];
    ok(&args);
    let page = read(&root.join("brandforge-options.html"));
    assert!(!root.join("brand").exists(), "no kit yet");
    assert!(page.contains("default-src 'none'"));
    assert!(
        !page.contains("src=") && !page.contains("href="),
        "loads nothing"
    );
    for size in ["200", "32", "16"] {
        assert!(page.contains(&format!("<svg width=\"{size}\"")), "{size}");
    }
    assert!(page.contains("class=\"dark\"") && page.contains("shape: hexagon"));
    ok(&args);
    assert_eq!(read(&root.join("brandforge-options.html")), page);
    write(&root.join("brandforge-options.html"), "mine");
    assert_eq!(brandforge(&args).status.code(), Some(2));
}

#[test]
fn a_family_member_upgrades_too() {
    let root = repo("upgrade-family");
    write(&root.join("family/brand.yaml"), FAMILY);
    let member = root.join("lib");
    ok(&[
        "init",
        text(&member),
        "--light",
        "--family",
        text(&root.join("family/brand.yaml")),
        "--name",
        "example-lib",
        "--tagline",
        "Reads example files.",
    ]);
    ok(&["build", text(&member)]);
    let mark = read(&member.join("brand/generated/mark.svg"));
    ok(&["upgrade", text(&member)]);
    ok(&["build", text(&member)]);
    assert_eq!(read(&member.join("brand/masters/mark.svg")), mark);
    ok(&["check", "--strict", text(&member)]);
}
