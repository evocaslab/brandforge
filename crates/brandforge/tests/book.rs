//! `brandforge book` writes the golden brand book and fragment byte for byte, offline, and only when bytes change.

#![allow(clippy::unwrap_used, reason = "test file")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn brandforge(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_brandforge"))
        .args(args)
        .output()
        .unwrap()
}

fn golden() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/sample-kit")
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

/// A copy of the sample kit without its generated files, in its own folder (`<root>/brand`).
fn sample(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("brandforge-book-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let kit = root.join("brand");
    for name in ["book", "fonts", "legal", "masters"] {
        copy_dir(&golden().join(name), &kit.join(name));
    }
    std::fs::copy(golden().join("brand.yaml"), kit.join("brand.yaml")).unwrap();
    root
}

fn run_ok(args: &[&str]) -> String {
    let output = brandforge(args);
    assert!(output.status.success(), "{args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn book_reproduces_the_golden_page_and_fragment() {
    let root = sample("golden");
    let dir = root.to_str().unwrap();
    let page = root.join("brand/generated/brand-book.html");
    let fragment = root.join("brand/brand-book-fragment.html");
    run_ok(&["build", dir]);
    let said = run_ok(&["book", dir]);
    assert!(said.starts_with("wrote "), "{said}");
    assert!(said.contains("(fonts embedded as base64: "), "{said}");
    run_ok(&["book", dir, "--fragment", fragment.to_str().unwrap()]);
    assert_eq!(
        std::fs::read(&page).unwrap(),
        std::fs::read(golden().join("generated/brand-book.html")).unwrap(),
        "brand-book.html"
    );
    assert_eq!(
        std::fs::read(&fragment).unwrap(),
        std::fs::read(golden().join("brand-book-fragment.html")).unwrap(),
        "brand-book-fragment.html"
    );
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn book_loads_nothing_from_the_network_and_is_idempotent() {
    let root = sample("offline");
    let dir = root.to_str().unwrap();
    let page = root.join("brand/generated/brand-book.html");
    run_ok(&["book", dir]);
    let first = std::fs::metadata(&page).unwrap().modified().unwrap();
    let text = std::fs::read_to_string(&page).unwrap();
    for needle in [
        "src=\"http",
        "href=\"http",
        "url(http",
        "url(//",
        "@import",
        "src=\"//",
    ] {
        assert!(!text.contains(needle), "{needle}");
    }
    run_ok(&["book", dir]);
    assert_eq!(std::fs::metadata(&page).unwrap().modified().unwrap(), first);
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn client_audience_hides_developer_parts() {
    let root = sample("client");
    let path = root.join("brand/brand.yaml");
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("\nbook:\n"));
    std::fs::write(
        &path,
        text.replace("\nbook:\n", "\nbook:\n  audience: client\n"),
    )
    .unwrap();
    run_ok(&["book", root.to_str().unwrap()]);
    let page = std::fs::read_to_string(root.join("brand/generated/brand-book.html")).unwrap();
    let developer = std::fs::read_to_string(golden().join("generated/brand-book.html")).unwrap();
    // The resolver and file-list sections, the file paths and the "generated" footer are for developers.
    for needle in [
        "id=\"resolve\"",
        "id=\"files\"",
        "<code>generated/",
        "<footer",
    ] {
        assert!(
            developer.contains(needle),
            "{needle} is in the developer page"
        );
        assert!(!page.contains(needle), "{needle}");
    }
    assert!(page.contains("id=\"colours\""));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn fragment_css_stays_inside_its_root_and_loads_nothing() {
    let root = sample("scoped");
    let fragment = root.join("fragment.html");
    run_ok(&[
        "book",
        root.to_str().unwrap(),
        "--fragment",
        fragment.to_str().unwrap(),
    ]);
    let text = std::fs::read_to_string(&fragment).unwrap();
    for needle in [
        "src=\"http",
        "url(http",
        "url(//",
        "@import",
        "src=\"//",
        "<script src",
        "<link",
    ] {
        assert!(!text.contains(needle), "{needle}");
    }
    // Every style rule names the root `.bk-book`; at-rules and keyframe steps are not selectors.
    let mut rules = 0;
    for block in text.split("<style").skip(1) {
        let css = block.split_once('>').unwrap().1;
        let css = css.split_once("</style>").unwrap().0;
        for selector in selectors(css) {
            assert!(selector.contains(".bk-book"), "unscoped: {selector}");
            rules += 1;
        }
    }
    assert!(rules > 50, "{rules}");
    std::fs::remove_dir_all(&root).unwrap();
}

/// The selector of each style rule (not at-rules, not keyframe steps), comments and strings aside.
fn selectors(css: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut head = String::new();
    // One entry per open block: whether it is a `@keyframes` block.
    let mut open: Vec<bool> = Vec::new();
    let mut quote = None;
    let mut rest = css;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
            head.push(c);
            continue;
        }
        match c {
            '/' if rest.starts_with('*') => {
                rest = rest.split_once("*/").map_or("", |(_, after)| after);
            }
            '"' | '\'' => {
                quote = Some(c);
                head.push(c);
            }
            '{' => {
                let selector = head.trim();
                if !selector.starts_with('@') && !open.contains(&true) {
                    out.push(selector.to_owned());
                }
                open.push(selector.starts_with("@keyframes"));
                head.clear();
            }
            '}' => {
                open.pop();
                head.clear();
            }
            ';' if !head.contains('(') => head.clear(),
            _ => head.push(c),
        }
    }
    out
}

#[test]
fn preview_is_the_same_command_and_out_picks_the_file() {
    let root = sample("alias");
    let dir = root.to_str().unwrap();
    let target = root.join("elsewhere/page.html");
    run_ok(&["build", dir]);
    let said = run_ok(&["preview", dir, "--out", target.to_str().unwrap()]);
    assert!(
        said.starts_with(&format!("wrote {}", target.display())),
        "{said}"
    );
    assert_eq!(
        std::fs::read(&target).unwrap(),
        std::fs::read(golden().join("generated/brand-book.html")).unwrap()
    );
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn bad_attribute_names_and_missing_kits_exit_2() {
    let root = sample("usage");
    let dir = root.to_str().unwrap();
    let fragment = root.join("f.html");
    let fragment = fragment.to_str().unwrap();
    let output = brandforge(&["book", dir, "--fragment", fragment, "--lang-attr", "a b"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .starts_with("brandforge: not an attribute name: 'a b'")
    );
    let nothing = root.join("nowhere");
    assert_eq!(
        brandforge(&["book", nothing.to_str().unwrap()])
            .status
            .code(),
        Some(2)
    );
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn folio_writes_the_pair_and_then_reports_unchanged() {
    let root = sample("folio");
    let dir = root.to_str().unwrap();
    let page = root.join("page");
    let page = page.to_str().unwrap();
    let said = run_ok(&["book", dir, "--folio", page]);
    assert!(said.ends_with(" written, 0 unchanged\n"), "{said}");
    for name in [
        "brand.fragment.html",
        "brand.fragment.json",
        "brand.tokens.css",
    ] {
        assert!(Path::new(page).join(name).is_file(), "{name}");
    }
    let manifest = std::fs::read_to_string(Path::new(page).join("brand.fragment.json")).unwrap();
    assert!(manifest.starts_with("{\n  \"folio_fragment\": 1,\n  \"id\": \"brand\""));
    let again = run_ok(&["book", dir, "--folio", page]);
    assert!(again.contains("0 written, "), "{again}");
    assert!(again.ends_with(" unchanged\n"), "{again}");
    let bad = brandforge(&["book", dir, "--folio", page, "--id", "Bad_Id"]);
    assert_eq!(bad.status.code(), Some(2));
    assert!(
        String::from_utf8(bad.stderr)
            .unwrap()
            .contains("fragment id 'Bad_Id' must be lower-case letters, digits and single dashes")
    );
    std::fs::remove_dir_all(&root).unwrap();
}

/// The fonts of the folio manifest and what was printed, for the sample kit with `edits` in its `brand.yaml`.
fn folio_fonts(tag: &str, edits: &[(&str, &str)]) -> (Vec<serde_json::Value>, String) {
    let root = sample(tag);
    let yaml = root.join("brand/brand.yaml");
    let mut text = std::fs::read_to_string(&yaml).unwrap();
    for (from, to) in edits {
        assert!(text.contains(from), "{from}");
        text = text.replace(from, to);
    }
    std::fs::write(&yaml, text).unwrap();
    let page = root.join("page");
    let output = brandforge(&[
        "book",
        root.to_str().unwrap(),
        "--folio",
        page.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{output:?}");
    // Notes go to stderr.
    let said = String::from_utf8(output.stderr).unwrap();
    let manifest = std::fs::read_to_string(page.join("brand.fragment.json")).unwrap();
    let manifest: serde_json::Value = serde_json::from_str(&manifest).unwrap();
    std::fs::remove_dir_all(&root).unwrap();
    (manifest["fonts"].as_array().unwrap().clone(), said)
}

#[test]
fn folio_lists_the_unicode_range_of_a_subset_file_only() {
    let (fonts, said) = folio_fonts(
        "folio-range",
        &[
            (
                "inter-regular-subset.woff2, weight: 400}",
                "inter-regular-subset.woff2, weight: 400, unicode_range: \"U+0000-00FF, U+0131\"}",
            ),
            (
                "inter-semibold-subset.woff2, weight: 600}",
                "inter-semibold-subset.woff2, weight: 600, unicode_range: null}",
            ),
        ],
    );
    assert_eq!(fonts[0]["unicode_range"], "U+0000-00FF, U+0131");
    assert_eq!(fonts[1].get("unicode_range"), None);
    assert!(!said.contains("unicode-range"), "{said}");
}

#[test]
fn folio_lists_a_variable_weight_range_as_a_string() {
    let (fonts, said) = folio_fonts(
        "folio-variable",
        &[
            (
                "inter-regular-subset.woff2, weight: 400}",
                "inter-regular-subset.woff2, weight: \"100 900\"}",
            ),
            (
                "inter-semibold-subset.woff2, weight: 600}",
                "inter-semibold-subset.woff2, weight: \"900 100\"}",
            ),
        ],
    );
    assert_eq!(fonts.len(), 1, "{fonts:?}");
    assert_eq!(fonts[0]["weight"], "100 900");
    assert!(
        said.contains("inter-semibold-subset.woff2 not listed"),
        "{said}"
    );
}

/// The overview document has no "Files" section (R-2611242022-878b); the book itself keeps it.
#[test]
fn folio_leaves_out_the_files_section_and_the_book_keeps_it() {
    let root = sample("folio-files");
    let dir = root.to_str().unwrap();
    let page = root.join("page");
    let fragment = root.join("f.html");
    run_ok(&["book", dir, "--folio", page.to_str().unwrap()]);
    run_ok(&["book", dir, "--fragment", fragment.to_str().unwrap()]);
    run_ok(&["book", dir]);

    let folio = std::fs::read_to_string(page.join("brand.fragment.html")).unwrap();
    assert!(!folio.contains("id=\"brand-files\""));
    let manifest = std::fs::read_to_string(page.join("brand.fragment.json")).unwrap();
    let manifest: serde_json::Value = serde_json::from_str(&manifest).unwrap();
    let ids: Vec<&str> = manifest["sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|section| section["id"].as_str().unwrap())
        .collect();
    assert!(ids.contains(&"brand-assets"), "{ids:?}");
    assert!(!ids.contains(&"brand-files"), "{ids:?}");

    let book = std::fs::read_to_string(root.join("brand/generated/brand-book.html")).unwrap();
    assert!(book.contains("id=\"files\""));
    let fragment = std::fs::read_to_string(&fragment).unwrap();
    assert!(fragment.contains("id=\"bk-files\""));
    std::fs::remove_dir_all(&root).unwrap();
}

/// The element with `id`, cut out as folio's `section_html` does for `sections:` (nested sections stay inside).
fn cut_section<'a>(html: &'a str, id: &str) -> &'a str {
    let at = html.find(&format!("id=\"{id}\"")).unwrap();
    let start = html[..at].rfind("<section").unwrap();
    let mut depth = 0_usize;
    for (index, _) in html[start..].match_indices('<') {
        let rest = &html[start + index..];
        if rest.starts_with("<section") {
            depth += 1;
        } else if rest.starts_with("</section>") {
            depth -= 1;
            if depth == 0 {
                return &html[start..start + index + "</section>".len()];
            }
        }
    }
    panic!("section {id} is not closed");
}

#[test]
fn a_single_folio_section_keeps_the_scoped_css() {
    let root = sample("folio-section");
    let page = root.join("page");
    run_ok(&[
        "book",
        root.to_str().unwrap(),
        "--folio",
        page.to_str().unwrap(),
    ]);
    let html = std::fs::read_to_string(page.join("brand.fragment.html")).unwrap();
    let css = std::fs::read_to_string(page.join("brand.tokens.css")).unwrap();
    let manifest = std::fs::read_to_string(page.join("brand.fragment.json")).unwrap();
    let manifest: serde_json::Value = serde_json::from_str(&manifest).unwrap();
    // The rules are scoped under `.bk-book`, so the cut-out element itself has to carry the class.
    let selectors = selectors(&css);
    assert!(selectors.iter().all(|s| s.contains(".bk-book")));
    assert!(
        selectors.iter().any(|s| s == ".bk-book"),
        "no variables rule"
    );
    let sections = manifest["sections"].as_array().unwrap();
    assert_ne!(sections.len(), 0);
    for section in sections {
        let id = section["id"].as_str().unwrap();
        let cut = cut_section(&html, id);
        let open = cut.split_once('>').unwrap().0;
        assert!(open.contains("class=\"bk-book\""), "{id}: {open}");
    }
    std::fs::remove_dir_all(&root).unwrap();
}

const SVG_A: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><circle cx="32" cy="32" r="22" fill="#0F766E"/></svg>"##;
const SVG_B: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect x="10" y="10" width="44" height="44" fill="#B45309"/></svg>"##;
const DEVELOPMENT: &str = r##"
development:
  items:
    - id: mark-tail
      title: {en: Mark tail curl, uk: Хвостик знака}
      kind: mark
      status: exploring
      pick: round
      variants:
        - {id: round, label: Round, author: Ana, date: "2026-11-20", path: dev/round.svg}
        - {id: square, label: Square, author: Bo, date: "2026-11-21", path: dev/square.svg}
        - {id: tints, label: Tints, author: Ana, date: "2026-11-22", colours: {teal: "#0F766E", amber: "#B45309"}}
      comments:
        - {id: c1, author: Bo, date: "2026-11-21", text: "Round reads better at 16 px."}
        - {id: c2, author: Ana, date: "2026-11-22", reply_to: c1, text: {en: "Agreed, keep round.", uk: "Згодна, лишаємо круглий."}}
"##;

/// The Python golden `tests/data/golden-dev-panel.html` (`tests/test_development.py`), byte for byte.
#[test]
fn development_panel_matches_the_python_golden() {
    let root = std::env::temp_dir().join(format!("brandforge-book-dev-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    run_ok(&["init", root.to_str().unwrap()]);
    let kit = root.join("brand");
    std::fs::create_dir_all(kit.join("dev")).unwrap();
    std::fs::write(kit.join("dev/round.svg"), SVG_A).unwrap();
    std::fs::write(kit.join("dev/square.svg"), SVG_B).unwrap();
    let path = kit.join("brand.yaml");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        &path,
        format!("{}\n{DEVELOPMENT}", text.trim_end_matches('\n')),
    )
    .unwrap();
    let brand = brandforge::load::load_brand(&kit).unwrap();
    let panel =
        brandforge::devtab::development_panel(&brandforge::preview::Page::new(&brand, ""), &kit)
            .unwrap();
    let want = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/golden-dev-panel.html"),
    )
    .unwrap();
    assert_eq!(format!("{panel}\n"), want);
    std::fs::remove_dir_all(&root).unwrap();
}

fn rule_body<'a>(css: &'a str, selector: &str) -> &'a str {
    let start = css
        .find(&format!("{selector}{{"))
        .map(|i| i + selector.len() + 1)
        .or_else(|| {
            css.find(&format!("{selector} {{"))
                .map(|i| i + selector.len() + 2)
        })
        .unwrap_or_else(|| panic!("missing rule for {selector}"));
    let end = css[start..].find('}').unwrap();
    &css[start..start + end]
}

fn assert_chip_rules(css: &str, prefix: &str) {
    assert!(
        !css.contains("radius: 999px"),
        "unexpected pill radius in CSS"
    );
    for class in [".badge", ".chip"] {
        let selector = format!("{prefix}{class}");
        let body = rule_body(css, &selector);
        for decl in [
            "display: inline-flex",
            "max-width: 100%",
            "min-width: 0",
            "overflow-wrap: anywhere",
            "border-radius: .5rem",
        ] {
            assert!(body.contains(decl), "{selector} missing {decl}: {body}");
        }
    }
}

/// Badges and tab filter chips follow the overview chip rules so long labels wrap at 320 px.
#[test]
fn badges_and_chips_follow_chip_rules() {
    let root = sample("chip-rules");
    let dir = root.to_str().unwrap();
    let fragment = root.join("fragment.html");
    let folio = root.join("folio");
    run_ok(&["book", dir]);
    run_ok(&["book", dir, "--fragment", fragment.to_str().unwrap()]);
    run_ok(&["book", dir, "--folio", folio.to_str().unwrap()]);

    let book = std::fs::read_to_string(root.join("brand/generated/brand-book.html")).unwrap();
    let book_css = book
        .split_once("<style>")
        .unwrap()
        .1
        .split_once("</style>")
        .unwrap()
        .0;
    assert_chip_rules(book_css, "");

    let frag = std::fs::read_to_string(&fragment).unwrap();
    let frag_css = frag
        .split_once("<style>")
        .unwrap()
        .1
        .split_once("</style>")
        .unwrap()
        .0;
    assert_chip_rules(frag_css, ".bk-book ");

    let folio_css = std::fs::read_to_string(folio.join("brand.tokens.css")).unwrap();
    assert_chip_rules(&folio_css, ".bk-book ");

    std::fs::remove_dir_all(&root).unwrap();
}
