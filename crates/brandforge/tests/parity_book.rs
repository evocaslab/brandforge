//! `booktext`, `preview_text` and `sheet` against the Python reference: text byte for byte.

use std::error::Error;
use std::fs;
use std::path::Path;

use brandforge::model::Animation;
use brandforge::{booktext, preview_text, sheet};
use serde_json::Value;

type TestResult = Result<(), Box<dyn Error>>;

fn vectors() -> Result<Value, Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/parity/book.json");
    Ok(serde_json::from_str(&fs::read_to_string(path)?)?)
}

fn cases<'a>(vectors: &'a Value, name: &str) -> Result<&'a Vec<Value>, Box<dyn Error>> {
    let found = vectors[name].as_array().ok_or("no such vector list")?;
    assert!(!found.is_empty(), "{name}");
    Ok(found)
}

fn text(value: &Value) -> Result<&str, Box<dyn Error>> {
    Ok(value.as_str().ok_or("not a string")?)
}

#[test]
fn unsafe_reasons_match() -> TestResult {
    let vectors = vectors()?;
    for case in cases(&vectors, "unsafe")? {
        let expected: Vec<&str> = case["result"]
            .as_array()
            .ok_or("result")?
            .iter()
            .map(text)
            .collect::<Result<_, _>>()?;
        let found = booktext::unsafe_reasons(text(&case["text"])?, text(&case["suffix"])?);
        assert_eq!(found, expected, "{case}");
    }
    Ok(())
}

#[test]
fn markdown_matches() -> TestResult {
    let vectors = vectors()?;
    for case in cases(&vectors, "markdown")? {
        assert_eq!(
            booktext::markdown(text(&case["text"])?),
            text(&case["result"])?,
            "{}",
            case["text"]
        );
    }
    Ok(())
}

#[test]
fn render_matches() -> TestResult {
    let vectors = vectors()?;
    for case in cases(&vectors, "render")? {
        assert_eq!(
            booktext::render(text(&case["text"])?, text(&case["suffix"])?),
            text(&case["result"])?,
            "{case}"
        );
    }
    Ok(())
}

#[test]
fn paragraphs_match() -> TestResult {
    let vectors = vectors()?;
    for case in cases(&vectors, "paragraphs")? {
        assert_eq!(
            booktext::paragraphs(text(&case["text"])?),
            text(&case["result"])?,
            "{}",
            case["text"]
        );
    }
    Ok(())
}

#[test]
fn interface_strings_match() -> TestResult {
    let vectors = vectors()?;
    let languages = vectors["ui"].as_object().ok_or("ui")?;
    assert_eq!(languages.len(), preview_text::CODES.len());
    for (code, strings) in languages {
        let strings = strings.as_object().ok_or("table")?;
        let table = preview_text::table(code);
        assert_eq!(table.len(), strings.len(), "{code}");
        for ((key, found), (name, expected)) in table.iter().zip(strings) {
            assert_eq!(key, name, "{code}: order");
            assert_eq!(*found, text(expected)?, "{code}.{key}");
        }
    }
    // A subtag of a known language uses its table; an unknown language falls back to English.
    assert_eq!(
        preview_text::ui("uk-UA", "print"),
        preview_text::ui("uk", "print")
    );
    assert_eq!(
        preview_text::ui("de", "print"),
        preview_text::ui("en", "print")
    );
    assert_eq!(preview_text::ui("en", "no such key"), None);
    for (code, expected) in vectors["samples"].as_object().ok_or("samples")? {
        assert_eq!(preview_text::sample(code), text(expected)?, "{code}");
    }
    assert_eq!(preview_text::sample("de-AT"), preview_text::sample("en"));
    assert_eq!(preview_text::sample("uk-UA"), preview_text::sample("uk"));
    Ok(())
}

#[test]
fn frame_sheets_match() -> TestResult {
    let vectors = vectors()?;
    for case in cases(&vectors, "sheet")? {
        let declared: Animation = serde_json::from_value(case["animation"].clone())?;
        let count = u32::try_from(case["count"].as_u64().ok_or("count")?)?;
        let index = usize::try_from(case["master"].as_u64().ok_or("master")?)?;
        let master = text(vectors["masters"].get(index).ok_or("master index")?)?;

        let times = sheet::frame_times(&declared, count).ok();
        match case["times"].get("ok") {
            Some(expected) => {
                let expected: Vec<f64> = expected
                    .as_array()
                    .ok_or("times")?
                    .iter()
                    .map(|time| Ok(text(time)?.parse()?))
                    .collect::<Result<_, Box<dyn Error>>>()?;
                assert_eq!(times, Some(expected), "{}", case["id"]);
            }
            None => assert!(times.is_none(), "{}", case["id"]),
        }

        let asset = format!("a{index}&<{count}>");
        let page = sheet::page(&asset, master, &declared, count).ok();
        let expected = case["page"].get("ok").map(text).transpose()?;
        assert_eq!(page.as_deref(), expected, "{} {count}", case["id"]);
    }
    Ok(())
}
