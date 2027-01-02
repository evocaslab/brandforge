//! The "Explorations" tab: who sees it, its tab markup and keys, print, and what `check` refuses in `development:`.

#![allow(clippy::unwrap_used, reason = "test file")]

use crate::temp_folder::TempFolder;
use std::path::Path;
use std::process::{Command, Output};

const BLOCK: &str = r##"development:
  items:
    - id: mark-tail
      title: {en: Mark tail curl, uk: Хвостик знака}
      kind: mark
      status: exploring
      variants:
        - {id: tints, label: Tints, author: Ana, date: "2026-11-22", colours: {teal: "#0F766E"}}
      comments:
        - {id: c1, author: Bo, date: "2026-11-21", text: Reads better at 16 px.}
"##;

fn brandforge(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_brandforge"))
        .args(args)
        .output()
        .unwrap()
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

/// A copy of the sample kit (`<root>/brand`) with `block` appended and `book_keys` added under `book:`.
fn sample(tag: &str, book_keys: &str, block: &str) -> TempFolder {
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/sample-kit");
    let root = TempFolder::new(&format!("explore-{tag}")).unwrap();
    let kit = root.join("brand");
    for name in ["book", "fonts", "legal", "masters"] {
        copy_dir(&golden.join(name), &kit.join(name));
    }
    let text = std::fs::read_to_string(golden.join("brand.yaml")).unwrap();
    assert!(
        !text.contains("\ndevelopment:"),
        "the sample kit has no block of its own"
    );
    let text = text.replace("\nbook:\n", &format!("\nbook:\n{book_keys}"));
    std::fs::write(
        kit.join("brand.yaml"),
        format!("{}\n{block}", text.trim_end_matches('\n')),
    )
    .unwrap();
    root
}

fn page(tag: &str, book_keys: &str, block: &str) -> String {
    let root = sample(tag, book_keys, block);
    let dir = root.to_str().unwrap();
    for command in ["build", "book"] {
        let output = brandforge(&[command, dir]);
        assert!(output.status.success(), "{command}: {output:?}");
    }
    let page = std::fs::read_to_string(root.join("brand/generated/brand-book.html")).unwrap();
    std::fs::remove_dir_all(&root).unwrap();
    page
}

/// `check` on a kit with `block` fails and says `needle`.
fn check_refuses(tag: &str, block: &str, needle: &str) {
    let root = sample(tag, "", block);
    let output = brandforge(&["check", root.to_str().unwrap()]);
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!output.status.success(), "{tag}: {said}");
    assert!(said.contains(needle), "{tag}: no {needle:?} in {said}");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn the_tab_follows_the_block_and_the_audience() {
    let tab = "id=\"panel-dev\"";
    assert!(page("shown", "", BLOCK).contains(tab));
    assert!(!page("none", "", "").contains(tab));
    assert!(!page("client", "  audience: client\n", BLOCK).contains(tab));
    let asked = "  audience: client\n  show_development: true\n";
    assert!(page("asked", asked, BLOCK).contains(tab));
}

#[test]
fn a_kit_can_rename_the_tab_and_both_hashes_open_it() {
    let default = page("name", "", BLOCK);
    for needle in [
        r#"<span data-lang="en" lang="en">Explorations</span>"#,
        r#"<span data-lang="uk" lang="uk">Пошуки</span>"#,
        r#"token === "dev" || token === "explorations""#,
    ] {
        assert!(default.contains(needle), "{needle}");
    }
    let renamed = page(
        "renamed",
        "  development_label: {en: Workshop, uk: Майстерня}\n",
        BLOCK,
    );
    for needle in [
        r#"<span data-lang="en" lang="en">Workshop</span>"#,
        r#"<span data-lang="uk" lang="uk">Майстерня</span>"#,
    ] {
        assert!(renamed.contains(needle), "{needle}");
    }
    assert!(!renamed.contains(r#"<span data-lang="en" lang="en">Explorations</span>"#));
}

#[test]
fn the_tabs_are_keyboard_operable_and_stay_out_of_print() {
    let html = page("a11y", "", BLOCK);
    for needle in [
        r#"role="tablist""#,
        r#"id="tab-brand" class="tab" data-tab="brand" aria-controls="panel-brand" aria-selected="true" tabindex="0""#,
        r#"id="tab-dev" class="tab" data-tab="dev" aria-controls="panel-dev" aria-selected="false" tabindex="-1""#,
        r#"role="tabpanel" id="panel-brand" class="tabpanel" aria-labelledby="tab-brand""#,
        r#"role="tabpanel" id="panel-dev" class="tabpanel" aria-labelledby="tab-dev""#,
        // Roving focus: arrows, Home and End move; only those keys are taken, so Tab still leaves the list.
        r#"event.key === "ArrowRight""#,
        r#"event.key === "ArrowLeft""#,
        r#"event.key === "Home""#,
        r#"event.key === "End""#,
        "if (next !== null) { event.preventDefault(); go(next); }",
        ".tabs, #panel-dev { display: none !important; }",
        r#":root[data-tab="dev"] #panel-brand { display: block !important; }"#,
    ] {
        assert!(html.contains(needle), "{needle}");
    }
}

/// The first bytes of each raster format: all that `check` and `book` read of one.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nsynthetic";
const JPG: &[u8] = b"\xff\xd8\xff\xe0synthetic";

/// The sample kit with one variant whose `path` is `dev/<name>`, holding `bytes`.
fn raster_kit(tag: &str, name: &str, bytes: &[u8]) -> TempFolder {
    let block = BLOCK.replace(
        r##"colours: {teal: "#0F766E"}"##,
        &format!("path: dev/{name}"),
    );
    let root = sample(tag, "", &block);
    let dev = root.join("brand/dev");
    std::fs::create_dir_all(&dev).unwrap();
    std::fs::write(dev.join(name), bytes).unwrap();
    root
}

#[test]
fn a_raster_variant_is_an_image_on_light_and_dark() {
    for (tag, name, bytes, uri) in [
        (
            "png",
            "draw.png",
            PNG,
            "data:image/png;base64,iVBORw0KGgpzeW50aGV0aWM=",
        ),
        (
            "jpg",
            "draw.JPG",
            JPG,
            "data:image/jpeg;base64,/9j/4HN5bnRoZXRpYw==",
        ),
        (
            "jpeg",
            "draw.jpeg",
            JPG,
            "data:image/jpeg;base64,/9j/4HN5bnRoZXRpYw==",
        ),
    ] {
        let root = raster_kit(tag, name, bytes);
        let dir = root.to_str().unwrap();
        for command in ["build", "book", "check"] {
            let output = brandforge(&[command, dir]);
            assert!(output.status.success(), "{tag} {command}: {output:?}");
        }
        let html = std::fs::read_to_string(root.join("brand/generated/brand-book.html")).unwrap();
        let image = format!(r#"<img src="{uri}" alt="Tints">"#);
        for theme in ["light", "dark"] {
            let panel = format!(r#"<div class="dv-panel dv-{theme}">{image}</div>"#);
            assert!(html.contains(&panel), "{tag}: no {panel}");
        }
        std::fs::remove_dir_all(&root).unwrap();
    }
}

#[test]
fn a_raster_variant_must_be_the_image_its_name_says() {
    for (tag, name, bytes) in [
        ("renamed", "draw.png", JPG),
        ("not-an-image", "draw.jpg", b"private notes".as_slice()),
    ] {
        let root = raster_kit(tag, name, bytes);
        let dir = root.to_str().unwrap();
        let check = brandforge(&["check", dir]);
        let said = String::from_utf8_lossy(&check.stdout).into_owned();
        assert!(!check.status.success(), "{tag}: {said}");
        assert!(said.contains("dev-variant-not-raster"), "{tag}: {said}");
        // `book` does not embed it either.
        assert!(brandforge(&["build", dir]).status.success(), "{tag}");
        assert!(!brandforge(&["book", dir]).status.success(), "{tag}");
        std::fs::remove_dir_all(&root).unwrap();
    }
}

#[test]
fn book_does_not_embed_a_raster_from_outside_the_kit() {
    let block = BLOCK.replace(r##"colours: {teal: "#0F766E"}"##, "path: ../outside.png");
    let root = sample("outside", "", &block);
    std::fs::write(root.join("outside.png"), PNG).unwrap();
    let dir = root.to_str().unwrap();
    assert!(brandforge(&["build", dir]).status.success());
    assert!(!brandforge(&["book", dir]).status.success());
    check_refuses("outside-check", &block, "leaves the kit directory");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn check_refuses_a_broken_block() {
    for name in ["dev/gone.png", "dev/gone.jpg"] {
        check_refuses(
            "raster-gone",
            &BLOCK.replace(r##"colours: {teal: "#0F766E"}"##, &format!("path: {name}")),
            "does not exist",
        );
    }
    check_refuses(
        "status",
        &BLOCK.replace("status: exploring", "status: maybe"),
        "maybe",
    );
    check_refuses(
        "target",
        &BLOCK.replace("status: exploring", "status: chosen"),
        "a chosen item must name the asset it became",
    );
    check_refuses(
        "date",
        &BLOCK.replace(r#"author: Bo, date: "2026-11-21", "#, "author: Bo, "),
        "date",
    );
    check_refuses(
        "path",
        &BLOCK.replace(r##"colours: {teal: "#0F766E"}"##, "path: dev/gone.svg"),
        "does not exist",
    );
}
