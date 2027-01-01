//! Core `values`: 3-5 for a kit alone, 1-5 own values for a product kit (the family's are implied, never copied),
//! the brand book orders mission, vision, values, and a value may carry `costs`.

#![allow(clippy::unwrap_used, reason = "test file")]

use crate::temp_folder::TempFolder;
use std::fmt::Write as _;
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

/// `n` values `{prefix}0`..; the first one carries a `costs` line. Empty for `n == 0`.
fn values_yaml(n: usize, prefix: &str) -> String {
    if n == 0 {
        return String::new();
    }
    let mut out = String::from("values:\n");
    for i in 0..n {
        write!(
            out,
            "  - word: {{en: {prefix}{i}, uk: U{prefix}{i}}}\n    line: {{en: Line {prefix}{i}., uk: Рядок {i}.}}\n    behaviour: {{en: Behaviour {prefix}{i}., uk: Поведінка {i}.}}\n"
        )
        .unwrap();
        if i == 0 {
            writeln!(out, "    costs: {{en: Cost {prefix}{i}., uk: Ціна {i}.}}").unwrap();
        }
    }
    out
}

/// A copy of the sample kit in `<root>/<folder>/` with `extra` appended to its `brand.yaml`.
fn kit(tag: &str, folder: &str, extra: &str) -> TempFolder {
    let root = TempFolder::new(&format!("values-{tag}")).unwrap();
    let dir = root.join(folder);
    for name in ["book", "fonts", "legal", "masters"] {
        copy_dir(&golden().join(name), &dir.join(name));
    }
    let yaml = std::fs::read_to_string(golden().join("brand.yaml")).unwrap();
    std::fs::write(dir.join("brand.yaml"), format!("{yaml}\n{extra}")).unwrap();
    root
}

fn run_ok(args: &[&str]) -> String {
    let output = brandforge(args);
    assert!(output.status.success(), "{args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

fn strict(root: &Path) -> Output {
    brandforge(&["check", "--strict", root.to_str().unwrap()])
}

fn book_html(root: &Path) -> String {
    let dir = root.to_str().unwrap();
    run_ok(&["build", dir]);
    run_ok(&["book", dir]);
    std::fs::read_to_string(root.join("brand/generated/brand-book.html")).unwrap()
}

#[test]
fn strict_check_passes_without_values_and_with_3_to_5() {
    for n in [0, 3, 5] {
        let root = kit(&format!("ok{n}"), "brand", &values_yaml(n, "V"));
        run_ok(&["build", root.to_str().unwrap()]);
        let output = strict(&root);
        assert!(output.status.success(), "{n} values: {output:?}");
        std::fs::remove_dir_all(&root).unwrap();
    }
}

#[test]
fn strict_check_refuses_one_two_or_six_values() {
    for n in [1, 2, 6] {
        let root = kit(&format!("bad{n}"), "brand", &values_yaml(n, "V"));
        let output = strict(&root);
        assert!(!output.status.success(), "{n} values passed: {output:?}");
        let text = String::from_utf8_lossy(&output.stdout).to_string()
            + &String::from_utf8_lossy(&output.stderr);
        assert!(text.contains("values:"), "{n}: {text}");
        assert!(!text.contains("must equal languages"), "{n}: {text}");
        std::fs::remove_dir_all(&root).unwrap();
    }
}

#[test]
fn book_orders_mission_vision_values_and_shows_costs() {
    let root = kit("order", "brand", &values_yaml(3, "Own"));
    let html = book_html(&root);
    let mission = html.find("We make everyday tools").unwrap();
    let vision = html.find("A workplace where nobody").unwrap();
    let values = html.find(">Own0<").unwrap();
    assert!(mission < vision && vision < values, "order");
    assert!(html.contains("Cost Own0."), "costs shown");
    assert_eq!(
        html.matches("Cost Own").count(),
        1,
        "only the value with costs"
    );
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn product_kit_lists_only_its_own_values_and_links_the_family() {
    let root = kit("family", "family", &values_yaml(3, "Fam"));
    let dir = root.join("brand");
    std::fs::create_dir_all(&dir).unwrap();
    let kit_yaml = |n: usize| {
        format!(
            "schema: 1\nextends: ../family/brand.yaml\n{}",
            values_yaml(n, "Own")
        )
    };
    // One own value is fine for a product kit.
    std::fs::write(dir.join("brand.yaml"), kit_yaml(1)).unwrap();
    let html = book_html(&root);
    assert!(html.contains(">Own0<"), "own value");
    assert!(!html.contains(">Own1<"), "only the one own value");
    assert!(!html.contains("Fam0"), "family values are never copied");
    assert!(
        html.contains(r#"<a href="../family/brand.yaml">../family/brand.yaml</a>"#),
        "link to the family file"
    );
    // A kit without own values still links the family and lists none of its values.
    std::fs::write(dir.join("brand.yaml"), kit_yaml(0)).unwrap();
    let html = book_html(&root);
    assert!(!html.contains("Fam0"), "family values are never copied");
    assert!(html.contains("family-values"), "family link");
    // Six own values are refused.
    std::fs::write(dir.join("brand.yaml"), kit_yaml(6)).unwrap();
    let refused = format!("{:?}", strict(&root));
    assert!(
        refused.contains("config-invalid"),
        "6 own values: {refused}"
    );
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn an_inherit_form_for_values_is_refused() {
    let root = kit(
        "inherit",
        "brand",
        "values:\n  inherit: ../family/brand.yaml\n",
    );
    let refused = format!("{:?}", strict(&root));
    assert!(refused.contains("config-invalid"), "{refused}");
    assert!(refused.contains("inherit"), "{refused}");
    std::fs::remove_dir_all(&root).unwrap();
}
