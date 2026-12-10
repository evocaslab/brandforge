//! The exporters, the terminal palette, the REUSE snippet and the YAML writer against the Python reference, byte for
//! byte.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;

use brandforge::exporters::{brand_yml, design_md, vale};
use brandforge::legal::reuse_snippet;
use brandforge::load::parse_brand;
use brandforge::pyyaml::safe_dump;
use brandforge::terminal::{palette_json, terminal_rows};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct Vectors {
    cases: BTreeMap<String, Case>,
}

#[derive(Deserialize)]
struct Case {
    brand_yaml: String,
    files: BTreeMap<String, String>,
    terminal: String,
    terminal_rows: Value,
    reuse: Option<String>,
}

fn read(name: &str) -> Result<String, std::io::Error> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/parity");
    fs::read_to_string(path.join(name))
}

#[test]
fn exports_are_the_python_bytes() -> Result<(), Box<dyn Error>> {
    let vectors: Vectors = serde_json::from_str(&read("export.json")?)?;
    for (name, case) in vectors.cases {
        let brand = parse_brand(&case.brand_yaml, None)?;
        let mut files = brand_yml::render(&brand);
        files.extend(vale::render(&brand));
        files.extend(design_md::render(&brand));
        let written: BTreeMap<String, String> = files
            .into_iter()
            .map(|(path, text)| (path.to_owned(), text))
            .collect();
        assert_eq!(
            written.keys().collect::<Vec<_>>(),
            case.files.keys().collect::<Vec<_>>(),
            "{name}"
        );
        for (path, text) in &case.files {
            assert_eq!(written.get(path), Some(text), "{name} {path}");
        }
        assert_eq!(palette_json(&brand), case.terminal, "{name}");
        let rows = serde_json::to_value(terminal_rows(&brand))?;
        assert_eq!(rows, case.terminal_rows, "{name}");
        assert_eq!(reuse_snippet(&brand), case.reuse, "{name}");
    }
    Ok(())
}

#[test]
fn yaml_is_written_as_pyyaml_writes_it() -> Result<(), Box<dyn Error>> {
    let cases: Vec<(Value, String)> = serde_json::from_str(&read("yaml.json")?)?;
    for (value, expected) in cases {
        assert_eq!(safe_dump(&value), expected, "{value}");
    }
    Ok(())
}
