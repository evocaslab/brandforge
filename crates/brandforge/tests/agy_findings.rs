//! Regression tests for the four findings of the 2026-12-13 agy review.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use brandforge::load::{load_brand, parse_brand};
use brandforge::model::TokenValue;
use brandforge::preview::{Page, custom_sections, render_fragment, render_preview};
use brandforge::svgtools::with_dark_style;
use brandforge::tokens::{is_safe_css_value, tokens_css};

type TestResult = Result<(), Box<dyn Error>>;

const MINIMAL_YAML: &str = r##"schema: 1
languages:
  - {code: en, label: EN, name: English}
default_language: en
name: {en: Example Co}
tagline: {en: Plain tools.}
mission: {en: Make plain tools.}
vision: {en: Plain tools everywhere.}
roles:
  paper: {light: "#FFFFFF", dark: "#0B1F1E"}
  surface: {light: "#F1F5F4", dark: "#12302E"}
  ink: {light: "#10231F", dark: "#E6F0EE"}
  primary: {light: "#0F766E", dark: "#5EEAD4"}
  on-primary: {light: "#FFFFFF", dark: "#0B1F1E"}
pairs:
  - {fg: ink, bg: paper, kind: text, level: aa}
fonts:
  sans:
    family: Inter
    fallback: [system-ui, sans-serif]
assets:
  - {id: mark, form: mark, path: masters/mark.svg}
"##;

const MARK_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><rect width="16" height="16" fill="#0F766E"/></svg>"##;

fn temp_dir(tag: &str) -> Result<PathBuf, Box<dyn Error>> {
    let dir = std::env::temp_dir().join(format!("brandforge-agy-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn write_minimal_kit(kit: &Path) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(kit.join("masters"))?;
    fs::write(kit.join("masters/mark.svg"), MARK_SVG)?;
    fs::write(kit.join("brand.yaml"), MINIMAL_YAML)?;
    Ok(())
}

#[cfg(unix)]
#[test]
fn extends_refuses_symlinks_leaving_the_repo() -> TestResult {
    let root = temp_dir("extends-symlink")?;
    let repo = root.join("repo");
    let kit = repo.join("kit");
    let outside = root.join("outside");
    fs::create_dir_all(repo.join(".git"))?;
    fs::create_dir_all(&kit)?;
    fs::create_dir_all(&outside)?;

    fs::write(outside.join("family.yaml"), MINIMAL_YAML)?;
    std::os::unix::fs::symlink(outside.join("family.yaml"), kit.join("family-link.yaml"))?;
    std::os::unix::fs::symlink(&outside, kit.join("dir-link"))?;

    // File symlink escaping the repo.
    fs::write(
        kit.join("brand.yaml"),
        "schema: 1\nextends: family-link.yaml\nname: {en: Child}\n",
    )?;
    let err = load_brand(&kit)
        .err()
        .ok_or("expected extends file symlink to be refused")?;
    assert!(
        err.to_string().contains("leaves the repository"),
        "unexpected error: {err}"
    );

    // Directory symlink escaping the repo.
    fs::write(
        kit.join("brand.yaml"),
        "schema: 1\nextends: dir-link/family.yaml\nname: {en: Child}\n",
    )?;
    let err = load_brand(&kit)
        .err()
        .ok_or("expected extends dir symlink to be refused")?;
    assert!(
        err.to_string().contains("leaves the repository"),
        "unexpected error: {err}"
    );

    // Symlink staying inside the repo is allowed and resolves relative to the real family dir.
    let family = repo.join("family");
    write_minimal_kit(&family)?;
    std::os::unix::fs::symlink(family.join("brand.yaml"), kit.join("inside-link.yaml"))?;
    fs::write(
        kit.join("brand.yaml"),
        "schema: 1\nextends: inside-link.yaml\nname: {en: Child}\n",
    )?;
    let brand = load_brand(&kit)?;
    assert_eq!(brand.family_dirs, vec!["../family"]);

    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn preview_refuses_downloads_and_sections_outside_kit() -> TestResult {
    let root = temp_dir("preview-containment")?;
    let kit = root.join("brand");
    write_minimal_kit(&kit)?;
    fs::write(root.join("secret.txt"), "TOP_SECRET_DOWNLOAD")?;
    fs::write(root.join("secret.md"), "TOP_SECRET_SECTION")?;

    // Download path escaping the kit is ignored in both standalone and fragment modes.
    let yaml_dl = format!(
        "{MINIMAL_YAML}book:\n  downloads:\n    - {{path: ../secret.txt, label: {{en: Secret}}}}\n"
    );
    let brand = parse_brand(&yaml_dl, Some(&kit.join("brand.yaml")))?;
    let html = render_preview(&kit, &brand)?;
    assert!(!html.contains("secret.txt"), "download leaked in preview");
    let frag = render_fragment(&kit, &brand, "lang", "data-theme")?;
    assert!(
        !frag.contains("VE9QX1NFQ1JFVF9ET1dOTE9BRA=="),
        "download content leaked in fragment"
    );

    // Section file escaping the kit returns an error.
    let yaml_sec = format!(
        "{MINIMAL_YAML}book:\n  sections:\n    - id: leak\n      title: {{en: Leak}}\n      files: {{en: ../secret.md}}\n"
    );
    let brand = parse_brand(&yaml_sec, Some(&kit.join("brand.yaml")))?;
    let page = Page::new(&brand, "");
    let err = custom_sections(&page, &kit)
        .err()
        .ok_or("expected escaping section file to be refused")?;
    assert!(
        err.to_string().contains("leaves the kit"),
        "unexpected error: {err}"
    );

    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[cfg(unix)]
#[test]
fn preview_refuses_symlinks_leaving_kit() -> TestResult {
    let root = temp_dir("preview-symlink")?;
    let kit = root.join("brand");
    write_minimal_kit(&kit)?;
    fs::write(root.join("secret.txt"), "TOP_SECRET_SYMLINK")?;
    std::os::unix::fs::symlink(root.join("secret.txt"), kit.join("leak.txt"))?;

    let yaml_dl = format!(
        "{MINIMAL_YAML}book:\n  downloads:\n    - {{path: leak.txt, label: {{en: Secret}}}}\n"
    );
    let brand = parse_brand(&yaml_dl, Some(&kit.join("brand.yaml")))?;
    let frag = render_fragment(&kit, &brand, "lang", "data-theme")?;
    assert!(
        !frag.contains("VE9QX1NFQ1JFVF9TWU1MSU5L"),
        "symlinked download content leaked in fragment"
    );

    let yaml_sec = format!(
        "{MINIMAL_YAML}book:\n  sections:\n    - id: leak\n      title: {{en: Leak}}\n      files: {{en: leak.txt}}\n"
    );
    let brand = parse_brand(&yaml_sec, Some(&kit.join("brand.yaml")))?;
    let page = Page::new(&brand, "");
    assert!(custom_sections(&page, &kit).is_err());

    let _ = fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn with_dark_style_handles_single_quoted_attributes() {
    let mut mapping = BTreeMap::new();
    mapping.insert("#0F766E".to_owned(), "#5EEAD4".to_owned());
    mapping.insert("#FFFFFF".to_owned(), "#10231F".to_owned());

    let svg = "<svg viewBox='0 0 4 4'><rect fill='#0f766e' stroke='#ffffff'/></svg>";
    let out = with_dark_style(svg, &mapping);
    assert!(
        out.contains(r##"[fill="#0F766E" i]{fill:#5EEAD4}"##),
        "missing fill rule: {out}"
    );
    assert!(
        out.contains(r##"[stroke="#FFFFFF" i]{stroke:#10231F}"##),
        "missing stroke rule: {out}"
    );
}

#[test]
fn tokens_quote_escapes_backslash_and_refuses_css_injection() -> TestResult {
    // Trailing or embedded backslashes in font family names must be escaped in CSS strings.
    let yaml_font = MINIMAL_YAML
        .replace("family: Inter", "family: 'Foo\\'")
        .replace(
            "fallback: [system-ui, sans-serif]",
            "fallback: ['Bar\\Baz', sans-serif]",
        );
    let brand = parse_brand(&yaml_font, None)?;
    let css = tokens_css(&brand);
    assert!(
        css.contains(r#"--font-sans: "Foo\\", "Bar\\Baz", sans-serif;"#),
        "unexpected font stack in CSS:\n{css}"
    );

    // Unsafe custom token values are refused at parse time.
    for bad in [
        "1px; } body { color: red }",
        "1px\n--injected: 2px",
        "1px /* comment */",
        "1px\\7d",
        "url(https://example.com/a.png)",
    ] {
        let yaml = format!("{MINIMAL_YAML}tokens:\n  evil:\n    x: {bad:?}\n");
        assert!(
            parse_brand(&yaml, None).is_err(),
            "expected {bad:?} to be refused"
        );
        assert!(!is_safe_css_value(bad), "expected {bad:?} to be unsafe");
    }

    // Even if a Brand is mutated in memory, tokens_css skips unsafe custom token values.
    let yaml_ok = format!("{MINIMAL_YAML}tokens:\n  space:\n    sm: 4px\n");
    let mut brand = parse_brand(&yaml_ok, None)?;
    if let Some(space) = brand.tokens.get_mut("space") {
        space.0.insert(
            "evil".to_owned(),
            TokenValue::Text("1px; } body { color: red }".to_owned()),
        );
    }
    let css = tokens_css(&brand);
    assert!(css.contains("--space-sm: 4px;"));
    assert!(!css.contains("--space-evil"));

    Ok(())
}
