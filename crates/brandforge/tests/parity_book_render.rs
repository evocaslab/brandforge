//! The whole brand book (page, fragment, folio pair) against the Python reference, by length and SHA-256.

#![allow(clippy::unwrap_used, reason = "test file")]

use std::error::Error;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use brandforge::folio::render_folio;
use brandforge::load::parse_brand;
use brandforge::preview::{render_fragment, render_preview};
use serde_json::Value;
use sha2::{Digest, Sha256};

type TestResult = Result<(), Box<dyn Error>>;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn text(value: &Value) -> Result<&str, Box<dyn Error>> {
    Ok(value.as_str().ok_or("not a string")?)
}

fn digest(data: &[u8]) -> Value {
    let mut hex = String::new();
    for byte in Sha256::digest(data) {
        write!(hex, "{byte:02x}").unwrap();
    }
    serde_json::json!([data.len(), hex])
}

#[test]
fn page_fragment_and_folio_match_python() -> TestResult {
    let path = root().join("tests/data/parity/book-render.json");
    let vectors: Value = serde_json::from_str(&fs::read_to_string(path)?)?;
    let outputs = vectors["outputs"].as_array().ok_or("outputs")?;
    assert_ne!(outputs.len(), 0);
    let mut ok = true;
    for row in outputs {
        let name = text(&row["brand"])?;
        let spec = &vectors["brands"][name];
        let kit = root().join(text(&vectors["kits"][text(&spec["kit"])?])?);
        let mut yaml = fs::read_to_string(kit.join("brand.yaml"))?;
        for edit in spec["edits"].as_array().ok_or("edits")? {
            yaml = yaml.replace(text(&edit[0])?, text(&edit[1])?);
        }
        let brand = parse_brand(&yaml, Some(&kit.join("brand.yaml")))?;
        ok &= bless(
            &digest(render_preview(&kit, &brand)?.as_bytes()),
            &row["page"],
        );
        ok &= bless(
            &digest(render_fragment(&kit, &brand, "lang", "data-theme")?.as_bytes()),
            &row["fragment"],
        );
        ok &= bless(
            &digest(render_fragment(&kit, &brand, "data-l", "class")?.as_bytes()),
            &row["fragment_attrs"],
        );
        let folio = render_folio(&kit, &brand, Path::new("/page"), "brand")?;
        let want = row["folio"].as_object().ok_or("folio")?;
        assert_eq!(folio.files.len(), want.len(), "{name} folio files");
        for (rel, data) in &folio.files {
            ok &= bless(&digest(data), &want[rel]);
        }
        let notes: Vec<&str> = row["notes"]
            .as_array()
            .ok_or("notes")?
            .iter()
            .map(text)
            .collect::<Result<_, _>>()?;
        assert_eq!(folio.notes, notes, "{name} notes");
    }
    assert!(ok);
    Ok(())
}

fn bless(got: &Value, want: &Value) -> bool {
    if got != want {
        println!("BLESS\t{got}\t{want}");
    }
    got == want
}
