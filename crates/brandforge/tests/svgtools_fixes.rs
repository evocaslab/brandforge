//! Regression tests for svgtools edge cases and check integration (`B-261214-brandforge-svgtools-crashes`).

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use brandforge::check::run_check;
use brandforge::svgtools::{
    PathError, inner_and_box, measure_extent, parse, path_points, tile_fill, with_dark_style,
};

type TestResult = Result<(), Box<dyn Error>>;

fn write_minimal_kit(name: &str, asset_form: &str, svg: &str) -> Result<PathBuf, Box<dyn Error>> {
    let kit = std::env::temp_dir()
        .join(format!("brandforge-svgtools-fixes-{}", std::process::id()))
        .join(name)
        .join("brand");
    if kit.exists() {
        fs::remove_dir_all(&kit)?;
    }
    fs::create_dir_all(kit.join("masters"))?;
    let yaml = format!(
        "schema: 1\n\
         languages: [en]\n\
         default_language: en\n\
         name: {{en: Example Co}}\n\
         tagline: {{en: Example tagline}}\n\
         roles:\n\
           ink: {{light: \"#10231F\", dark: \"#E6F0EE\"}}\n\
           paper: {{light: \"#FFFFFF\", dark: \"#0B1F1E\"}}\n\
           primary: {{light: \"#0F766E\", dark: \"#5EEAD4\"}}\n\
         pairs:\n\
           - {{fg: ink, bg: paper, kind: text, level: aa, use: Body}}\n\
         assets:\n\
           - {{id: mark, form: {asset_form}, path: masters/mark.svg}}\n\
         legal:\n\
           owner: Example Co\n\
           artwork_license: CC-BY-4.0\n"
    );
    fs::write(kit.join("brand.yaml"), yaml)?;
    fs::write(kit.join("masters/mark.svg"), svg)?;
    Ok(kit)
}

fn cleanup(kit: &Path) {
    if let Some(parent) = kit.parent() {
        let _ = fs::remove_dir_all(parent);
    }
}

#[test]
fn number_after_close_is_handled_as_bad_path() -> TestResult {
    let err = path_points("M0 0 Z 5 5")
        .err()
        .ok_or("expected path error")?;
    assert_eq!(err, PathError::NumberAfterClose);
    assert!(err.is_value_error());

    let root = parse(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><path d="M0 0 Z 5 5"/></svg>"#,
    )?;
    let extent = measure_extent(&root)?.ok_or("expected extent")?;
    assert_eq!(extent.unverified, ["<path> unexpected number after 'Z'"]);

    let tile_root = parse(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><path d="M0 0 Z 1" fill="#111"/><circle r="1"/></svg>"##,
    )?;
    assert_eq!(tile_fill(&tile_root)?, None);

    let kit = write_minimal_kit(
        "number-after-close",
        "maskable",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M0 0 Z 5 5" fill="#0F766E"/></svg>"##,
    )?;
    let report = run_check(&kit)?;
    cleanup(&kit);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "safe-zone-unverified"),
        "expected safe-zone-unverified, got {:?}",
        report.findings
    );
    Ok(())
}

#[test]
fn compact_arc_flags_succeed() -> TestResult {
    assert_eq!(
        path_points("M0 0 a1 1 0 011 1")?,
        path_points("M0 0 a1 1 0 0 1 1 1")?
    );
    assert_eq!(
        path_points("M0 0 a1 1 0 00 1 1")?,
        path_points("M0 0 a1 1 0 0 0 1 1")?
    );
    assert_eq!(
        path_points("M0 0 a1 1 0 11.5.5")?,
        path_points("M0 0 a1 1 0 1 1 0.5 0.5")?
    );
    assert_eq!(
        path_points("M0 0 a1 1 0 01-1-1")?,
        path_points("M0 0 a1 1 0 0 1 -1 -1")?
    );

    let kit = write_minimal_kit(
        "compact-arc",
        "maskable",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M32 32 a1 1 0 011 1" fill="#0F766E"/></svg>"##,
    )?;
    let report = run_check(&kit)?;
    cleanup(&kit);
    assert!(
        !report
            .findings
            .iter()
            .any(|f| f.code == "safe-zone-unverified"),
        "unexpected safe-zone-unverified: {:?}",
        report.findings
    );
    Ok(())
}

#[test]
fn entity_declaration_reports_svg_invalid() -> TestResult {
    let kit = write_minimal_kit(
        "entity-decl",
        "mark",
        r#"<!DOCTYPE svg [<!ENTITY x "y">]><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"/>"#,
    )?;
    let report = run_check(&kit)?;
    cleanup(&kit);
    assert!(
        report.findings.iter().any(|f| f.code == "svg-invalid"),
        "expected svg-invalid, got {:?}",
        report.findings
    );
    Ok(())
}

#[test]
fn inner_and_box_and_dark_style_handle_self_closing_namespaced_and_comments() -> TestResult {
    assert_eq!(
        inner_and_box("<svg viewBox='0 0 1 1'/>")?,
        ("", "0 0 1 1".to_owned())
    );
    assert_eq!(
        inner_and_box(
            "<svg:svg xmlns:svg='http://www.w3.org/2000/svg' viewBox='0 0 1 1'><g/></svg:svg>"
        )?,
        ("<g/>", "0 0 1 1".to_owned())
    );
    assert_eq!(
        inner_and_box("<!-- <svg> --><svg viewBox='0 0 1 1'><g/></svg>")?,
        ("<g/>", "0 0 1 1".to_owned())
    );

    let mapping = BTreeMap::from([("#0F766E".to_owned(), "#5EEAD4".to_owned())]);
    assert_eq!(
        with_dark_style(
            "<!-- <svg> --><svg viewBox='0 0 4 4'><rect fill='#0f766e'/></svg>",
            &mapping
        ),
        "<!-- <svg> --><svg viewBox='0 0 4 4'><style>@media (prefers-color-scheme: dark){[fill=\"#0F766E\" i]{fill:#5EEAD4}}</style><rect fill='#0F766E'/></svg>"
    );
    Ok(())
}
