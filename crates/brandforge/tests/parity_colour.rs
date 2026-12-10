//! The resolver, the asset list, contrast and colour-vision rows agree with the Python reference.

#![allow(clippy::unwrap_used, reason = "test file")]

use brandforge::assets::{AssetRecord, Request, parse_form, records, resolve};
use brandforge::colour::{Deficiency, Rgb, contrast_rows, cvd_rows, delta_e, ratio};
use brandforge::load::parse_brand;
use brandforge::model::Theme;
use serde_json::Value;

const COLOURS: &str = include_str!("../../../tests/data/parity/colour.json");
const ROWS: &str = include_str!("../../../tests/data/parity/sample-rows.json");
const RESOLVE: &str = include_str!("../../../tests/data/resolve-vectors.json");
const SAMPLE: &str = include_str!("../../../src/brandforge/templates/init/brand.yaml");

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn rgb(value: &Value) -> Rgb {
    Rgb::parse(value.as_str().unwrap()).unwrap()
}

/// Equal, with floats within 1e-9 (libm differences between the two languages).
fn assert_close(found: &Value, expected: &Value, at: &str) {
    match (found, expected) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            assert!((a - b).abs() < 1e-9, "{at}: {a} != {b}");
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{at}: length");
            for (index, (a, b)) in a.iter().zip(b).enumerate() {
                assert_close(a, b, &format!("{at}[{index}]"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(
                a.keys().collect::<Vec<_>>(),
                b.keys().collect::<Vec<_>>(),
                "{at}: keys"
            );
            for (key, value) in a {
                assert_close(value, &b[key], &format!("{at}.{key}"));
            }
        }
        _ => assert_eq!(found, expected, "{at}"),
    }
}

#[test]
fn colour_functions_match_python() {
    let vectors = json(COLOURS);
    for colour in vectors["colours"].as_array().unwrap() {
        let value = rgb(&colour["hex"]);
        assert_close(&serde_json::json!(value.lab()), &colour["lab"], "lab");
        for kind in Deficiency::ALL {
            assert_eq!(
                value.simulate(kind).hex(),
                colour["simulated"][kind.name()].as_str().unwrap(),
                "{value:?} {}",
                kind.name()
            );
        }
    }
    for pair in vectors["pairs"].as_array().unwrap() {
        let (first, second) = (rgb(&pair["first"]), rgb(&pair["second"]));
        let at = format!("{} {}", first.hex(), second.hex());
        assert_close(
            &serde_json::json!(ratio(first, second)),
            &pair["ratio"],
            &at,
        );
        assert_close(
            &serde_json::json!(delta_e(first, second)),
            &pair["delta_e"],
            &at,
        );
    }
}

#[test]
fn sample_kit_rows_match_python() {
    let brand = parse_brand(SAMPLE, None).unwrap();
    let expected = json(ROWS);
    let found = |value: serde_json::Result<Value>| value.unwrap();
    assert_close(
        &found(serde_json::to_value(records(&brand))),
        &expected["records"],
        "records",
    );
    assert_close(
        &found(serde_json::to_value(contrast_rows(&brand))),
        &expected["contrast"],
        "contrast",
    );
    assert_close(
        &found(serde_json::to_value(cvd_rows(&brand, true))),
        &expected["cvd"],
        "cvd",
    );
}

#[test]
fn resolver_matches_the_shared_vectors() {
    let vectors = json(RESOLVE);
    let items: Vec<AssetRecord> = serde_json::from_value(vectors["records"].clone()).unwrap();
    for case in vectors["cases"].as_array().unwrap() {
        let found = parse_form(case["form"].as_str().unwrap()).and_then(|form| {
            let request = Request {
                form,
                size: u32::try_from(case["size"].as_u64().unwrap()).unwrap(),
                theme: serde_json::from_value::<Theme>(case["theme"].clone()).ok(),
                reduced_motion: case["reduced_motion"].as_bool().unwrap(),
            };
            resolve(&items, request)
        });
        let path = found.map(|(record, _)| record.path.as_str());
        let matched = found.map(|(_, form)| serde_json::to_value(form).unwrap());
        assert_eq!(path, case["path"].as_str(), "{}", case["name"]);
        assert_eq!(
            matched.as_ref().and_then(Value::as_str),
            case["matched"].as_str(),
            "{}",
            case["name"]
        );
    }
}
