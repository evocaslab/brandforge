//! Parity with the Python reference: the sample kit loads, and the Rust-generated JSON Schema gives the same verdict
//! as `brand.schema.json` (the Python-generated one) on the sample kit and on single-fault mutations of it.

#![expect(clippy::expect_used, clippy::type_complexity, reason = "test file")]
#![allow(clippy::unwrap_used, reason = "test file")]

use std::path::PathBuf;

use serde_json::{Value, json};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn sample_text() -> String {
    std::fs::read_to_string(root().join("src/brandforge/templates/init/brand.yaml"))
        .expect("sample kit")
}

fn python_schema() -> Value {
    let text = std::fs::read_to_string(root().join("src/brandforge/brand.schema.json"))
        .expect("python schema");
    serde_json::from_str(&text).expect("schema json")
}

fn sample_json() -> Value {
    let doc: Value = serde_saphyr::from_str(&sample_text()).expect("sample yaml");
    doc
}

fn accepts(schema: &Value, doc: &Value) -> bool {
    jsonschema::draft202012::new(schema)
        .expect("valid schema")
        .is_valid(doc)
}

#[test]
fn sample_kit_loads_and_is_consistent() {
    let brand = brandforge::model::parse_brand(&sample_text()).expect("sample kit loads");
    assert_eq!(brand.schema_version, 1);
    assert!(!brand.assets.is_empty());
}

#[test]
fn generated_schema_is_stable() {
    assert_eq!(
        brandforge::model::json_schema(),
        brandforge::model::json_schema()
    );
}

#[test]
fn schemas_agree_on_sample_and_mutations() {
    let rust = brandforge::model::json_schema();
    let python = python_schema();
    let base = sample_json();
    assert!(
        accepts(&python, &base),
        "python schema accepts the sample kit"
    );
    assert!(accepts(&rust, &base), "rust schema accepts the sample kit");

    let mutations: Vec<(&str, Box<dyn Fn(&mut Value)>)> = vec![
        ("unknown top-level key", Box::new(|d| d["bogus"] = json!(1))),
        ("wrong schema number", Box::new(|d| d["schema"] = json!(2))),
        (
            "missing name",
            Box::new(|d| {
                d.as_object_mut().unwrap().remove("name");
            }),
        ),
        (
            "bad hex",
            Box::new(|d| {
                let role = d["roles"]
                    .as_object_mut()
                    .unwrap()
                    .values_mut()
                    .next()
                    .unwrap();
                role["light"] = json!("red");
            }),
        ),
        (
            "bad slug in default role key",
            Box::new(|d| {
                let roles = d["roles"].as_object_mut().unwrap();
                let first = roles.values().next().unwrap().clone();
                roles.insert("Bad Key".into(), first);
            }),
        ),
        ("empty languages", Box::new(|d| d["languages"] = json!([]))),
        (
            "bad form",
            Box::new(|d| d["assets"][0]["form"] = json!("nope")),
        ),
        (
            "negative budget",
            Box::new(|d| d["budgets"] = json!({"svg_bytes": 0})),
        ),
        (
            "unknown asset key",
            Box::new(|d| d["assets"][0]["extra"] = json!(true)),
        ),
        (
            "bad language code",
            Box::new(|d| d["default_language"] = json!("EN!")),
        ),
        (
            "unknown voice key",
            Box::new(|d| d["voice"]["tone"] = json!("calm")),
        ),
        (
            "empty banned word",
            Box::new(|d| d["voice"]["banned"]["en"][0]["word"] = json!("")),
        ),
        (
            "padded spelling",
            Box::new(|d| d["voice"]["spellings"] = json!(["Example Co "])),
        ),
        (
            "budget ok",
            Box::new(|d| d["budgets"] = json!({"svg_bytes": 100})),
        ),
    ];
    for (name, mutate) in mutations {
        let mut doc = base.clone();
        mutate(&mut doc);
        assert_eq!(
            accepts(&python, &doc),
            accepts(&rust, &doc),
            "verdicts differ on mutation: {name}"
        );
    }
}
