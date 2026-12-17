//! `tokens.json` and `tokens.css` against the Python reference, byte for byte.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;

use brandforge::load::parse_brand;
use brandforge::tokens::{tokens_css, tokens_json};
use serde::Deserialize;

#[derive(Deserialize)]
struct Vectors {
    cases: BTreeMap<String, Case>,
}

#[derive(Deserialize)]
struct Case {
    brand_yaml: String,
    json: String,
    css: String,
}

#[test]
fn tokens_are_the_python_bytes() -> Result<(), Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/parity/tokens.json");
    let vectors: Vectors = serde_json::from_str(&fs::read_to_string(path)?)?;
    for (name, case) in vectors.cases {
        let brand = parse_brand(&case.brand_yaml, None)?;
        assert_eq!(tokens_json(&brand), case.json, "{name}");
        assert_eq!(tokens_css(&brand), case.css, "{name}");
    }
    Ok(())
}
