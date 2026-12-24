//! `preview` (the page-assembly helpers) against the Python reference: text byte for byte.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use crate::recorded::as_recorded;
use brandforge::load::parse_brand;
use brandforge::model::{Brand, Form};
use brandforge::preview::{self, Page};
use serde_json::Value;

type TestResult = Result<(), Box<dyn Error>>;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn vectors(file: &str) -> Result<Value, Box<dyn Error>> {
    let path = root().join("tests/data/parity").join(file);
    Ok(serde_json::from_str(&fs::read_to_string(path)?)?)
}

fn text(value: &Value) -> Result<&str, Box<dyn Error>> {
    Ok(value.as_str().ok_or("not a string")?)
}

fn strings(value: &Value) -> Result<Vec<&str>, Box<dyn Error>> {
    value
        .as_array()
        .ok_or("not a list")?
        .iter()
        .map(text)
        .collect()
}

fn brand_of(vectors: &Value, id: &str) -> Result<(PathBuf, Brand), Box<dyn Error>> {
    let spec = &vectors["brands"][id];
    let kit = root().join(text(&vectors["kits"][text(&spec["kit"])?])?);
    let mut yaml = fs::read_to_string(kit.join("brand.yaml"))?;
    for edit in spec["edits"].as_array().ok_or("edits")? {
        yaml = yaml.replace(text(&edit[0])?, text(&edit[1])?);
    }
    let brand = parse_brand(&yaml, Some(&kit.join("brand.yaml")))?;
    Ok((kit, brand))
}

fn rows(vectors: &Value) -> Result<&Vec<Value>, Box<dyn Error>> {
    let found = vectors["outputs"].as_array().ok_or("outputs")?;
    assert_ne!(found.len(), 0);
    Ok(found)
}

#[test]
fn icons_and_helpers_match() -> TestResult {
    let vectors = vectors("book-page.json")?;
    for (name, expected) in vectors["icons"].as_object().ok_or("icons")? {
        assert_eq!(preview::icons(name), text(expected)?, "{name}");
    }
    for (name, expected) in vectors["mode_icons"].as_object().ok_or("modes")? {
        assert_eq!(preview::mode_icon(name), text(expected)?, "{name}");
    }
    for pair in vectors["data_uri"].as_array().ok_or("data_uri")? {
        assert_eq!(preview::data_uri(text(&pair[0])?), text(&pair[1])?);
    }
    for pair in vectors["adapt"].as_array().ok_or("adapt")? {
        assert_eq!(preview::adapt(text(&pair[0])?, "#123456"), text(&pair[1])?);
    }
    Ok(())
}

#[test]
fn chrome_matches() -> TestResult {
    let vectors = vectors("book-page.json")?;
    for row in rows(&vectors)? {
        let id = text(&row["brand"])?;
        let (_, brand) = brand_of(&vectors, id)?;
        let page = Page::new(&brand, text(&row["idp"])?);
        let keys = ["theme", "light", "print", "scroll_label", "footer"];
        let ui: Vec<String> = keys.iter().map(|k| page.ui(k)).collect();
        assert_eq!(ui, strings(&row["ui"])?, "{id} ui");
        assert_eq!(page.loc(&brand.name), text(&row["loc"])?, "{id} loc");
        assert_eq!(page.sid("x"), text(&row["sid"])?, "{id} sid");
        assert_eq!(
            preview::theme_menu(&page),
            text(&row["theme_menu"])?,
            "{id}"
        );
        assert_eq!(
            preview::language_menu(&page),
            text(&row["language_menu"])?,
            "{id}"
        );
        assert_eq!(
            preview::print_button(&page),
            text(&row["print_button"])?,
            "{id}"
        );
        let tile_rows: Vec<String> = ["light", "dark"]
            .iter()
            .map(|theme| preview::tile_row(&page, theme, "i0l"))
            .collect();
        assert_eq!(tile_rows, strings(&row["tile_rows"])?, "{id}");
        let mut css = vec!["a{}".to_owned()];
        let names = preview::tiles(
            &mut css,
            "<svg fill='currentColor'/>",
            "<svg stroke='currentColor'/>",
            ("#112233", "#AABBCC"),
        );
        assert_eq!(vec![names.0, names.1], strings(&row["tiles"]["names"])?);
        assert_eq!(css, strings(&row["tiles"]["css"])?);
        assert_eq!(
            preview::card("<b>t</b>", "meta", "<p>rows</p>", "<i>note</i>"),
            text(&row["card"])?
        );
        for label in row["labels"].as_array().ok_or("labels")? {
            let asset = brand
                .assets
                .iter()
                .find(|a| a.id == text(&label["asset"]).unwrap_or_default())
                .ok_or("asset")?;
            let form: Form = serde_json::from_value(label["form"].clone())?;
            let found = preview::label_of(&page, asset, form);
            let expected: Vec<(&str, &str)> = label["out"]
                .as_object()
                .ok_or("out")?
                .iter()
                .map(|(k, v)| Ok((k.as_str(), text(v)?)))
                .collect::<Result<_, Box<dyn Error>>>()?;
            let got: Vec<(&str, &str)> = found
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            assert_eq!(got, expected, "{id} label");
        }
        assert_eq!(preview::theme_css(&brand), text(&row["theme_css"])?, "{id}");
        let scoped: Vec<String> = ["data-theme", "data-bs-theme"]
            .iter()
            .map(|attr| preview::theme_css_scoped(&brand, attr))
            .collect();
        assert_eq!(scoped, strings(&row["theme_css_scoped"])?, "{id}");
        assert_eq!(
            preview::visibility_css(&page.codes),
            text(&row["visibility_css"])?,
            "{id}"
        );
        let vis: Vec<String> = ["lang", "data-lang"]
            .iter()
            .map(|attr| preview::visibility_css_scoped(&brand, attr))
            .collect();
        assert_eq!(vis, strings(&row["visibility_css_scoped"])?, "{id}");
    }
    Ok(())
}

#[test]
fn sections_match() -> TestResult {
    let vectors = vectors("book-sections.json")?;
    for row in rows(&vectors)? {
        let id = text(&row["brand"])?;
        let (kit, brand) = brand_of(&vectors, id)?;
        let page = Page::new(&brand, text(&row["idp"])?);
        let check = |name: &str, found: String| -> TestResult {
            let found = String::from_utf8(as_recorded(found.as_bytes()))?;
            assert_eq!(found, text(&row[name])?, "{id} {name}");
            Ok(())
        };
        check("story", preview::story(&page))?;
        check("candidates", preview::candidates(&page))?;
        check("legal", preview::legal(&page))?;
        check("voice", preview::voice(&page))?;
        check("footer", preview::footer(&page))?;
        let heroes: Vec<String> = ["h1", "h2"]
            .iter()
            .map(|t| preview::hero(&page, t))
            .collect();
        assert_eq!(heroes, strings(&row["hero"])?, "{id} hero");
        let custom = preview::custom_sections(&page, &kit)?;
        assert_eq!(custom, text(&row["custom_sections"]["ok"])?, "{id} custom");
        let html = format!(
            "{}{}",
            r#"<section><h2>One</h2><div class="scroll" tabindex="0" role="region" aria-label="x">t</div><h3>Two</h3><div class="scroll" tabindex="0" role="region" aria-label="">u</div><div class="scroll" tabindex="0" role="region" aria-label="y">v</div><h4>no</h4></section>"#,
            preview::candidates(&page)
        );
        check("name_regions", preview::name_regions(&page, &html))?;
    }
    Ok(())
}

#[test]
fn colour_tables_match() -> TestResult {
    let vectors = vectors("book-colours.json")?;
    for row in rows(&vectors)? {
        let id = text(&row["brand"])?;
        let (_, brand) = brand_of(&vectors, id)?;
        let page = Page::new(&brand, text(&row["idp"])?);
        let mut css = vec![
            "x{}".to_owned(),
            ".cv-0F766E{background:#0F766E}".to_owned(),
        ];
        assert_eq!(
            preview::colour_tables(&page, &mut css),
            text(&row["colour_tables"])?,
            "{id}"
        );
        assert_eq!(css, strings(&row["colour_css"])?, "{id} css");
    }
    Ok(())
}
