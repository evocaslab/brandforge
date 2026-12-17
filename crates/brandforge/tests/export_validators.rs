//! The `brand-yml` and `design-md` exports against their specs, not only against recorded bytes.
//!
//! brand.yml's published `brand.schema.json` is filtered from Quarto's schemas and keeps Quarto's own `object`
//! keyword, which a JSON Schema validator ignores: as published it accepts almost any document. So the document is
//! checked twice, against the schema as published and against a strict copy (`object` becomes `type` and
//! `properties`; `closed` and `required` come from `brand.schema.yml`), then for the two references the schema
//! cannot express. DESIGN.md (Google Labs, `alpha`) has no schema: its front matter and section order are checked by
//! hand.

use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::Path;

use brandforge::exporters::{brand_yml, design_md};
use brandforge::load::parse_brand;
use regex::Regex;
use serde_json::{Map, Value, json};

const THEME: [&str; 12] = [
    "foreground",
    "background",
    "primary",
    "secondary",
    "tertiary",
    "success",
    "info",
    "warning",
    "danger",
    "light",
    "dark",
    "link",
];
/// The sections the spec knows, in its order.
const SECTIONS: [&str; 10] = [
    "Overview",
    "Colors",
    "Typography",
    "Layout",
    "Elevation & Depth",
    "Shapes",
    "Motion & Micro-interaction",
    "Voice & Content Strategy",
    "Components",
    "Do's and Don'ts",
];
const ALIASES: [(&str, &str); 5] = [
    ("Brand & Style", "Overview"),
    ("Layout & Spacing", "Layout"),
    ("Elevation", "Elevation & Depth"),
    ("Motion & Micro-interactions", "Motion & Micro-interaction"),
    ("Motion", "Motion & Micro-interaction"),
];
const TYPOGRAPHY_KEYS: [&str; 7] = [
    "fontFamily",
    "fontSize",
    "fontWeight",
    "lineHeight",
    "letterSpacing",
    "fontFeature",
    "fontVariation",
];
const MOTION_KEYS: [&str; 3] = ["duration", "delay", "timingFunction"];

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn read(path: &str) -> Result<String, std::io::Error> {
    fs::read_to_string(root().join(path))
}

/// The brand kits of the export vectors: the sample, one with every branch, a bare one.
fn kits() -> Outcome<Vec<(String, String)>> {
    let vectors: Value = serde_json::from_str(&read("tests/data/parity/export.json")?)?;
    let cases = vectors["cases"].as_object().ok_or("no cases")?;
    cases
        .iter()
        .map(|(name, case)| {
            let text = case["brand_yaml"].as_str().ok_or("no brand_yaml")?;
            Ok((name.clone(), text.to_owned()))
        })
        .collect()
}

/// Quarto's `{"object": {"properties": P}}` as `{"type": "object", "properties": P}`.
fn standard(node: &Value) -> Value {
    match node {
        Value::Array(items) => Value::Array(items.iter().map(standard).collect()),
        Value::Object(map) => {
            let mut out: Map<String, Value> = map
                .iter()
                .filter(|(key, _)| *key != "object")
                .map(|(key, value)| (key.clone(), standard(value)))
                .collect();
            if let Some(object) = map.get("object") {
                out.insert("type".to_owned(), json!("object"));
                if let Some(properties) = object.get("properties") {
                    out.insert("properties".to_owned(), standard(properties));
                }
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}

fn pascal(id: &str) -> String {
    id.split('-')
        .map(|part| {
            let mut chars = part.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(chars).collect()
            })
        })
        .collect()
}

/// The schema as published and the strict copy of it.
fn brand_yml_schemas() -> Outcome<[(&'static str, Value); 2]> {
    let mut published: Value =
        serde_json::from_str(&read("tests/fixtures/brand-yml/brand.schema.json")?)?;
    // Upstream's export refers to this definition and leaves it out. `false`: an export that ever writes a line
    // height fails here and gets looked at.
    published["$defs"]["LineHeightNumberString"] = json!(false);
    let quarto: Vec<Value> =
        serde_saphyr::from_str(&read("tests/fixtures/brand-yml/brand.schema.yml")?)?;
    let mut strict = standard(&published);
    for item in &quarto {
        let (Some(shape), Some(id)) = (item.get("object"), item["id"].as_str()) else {
            continue;
        };
        // A definition with `super` inherits properties the JSON export drops.
        if shape.get("super").is_some() {
            continue;
        }
        let Some(definition) = strict["$defs"]
            .get_mut(pascal(id))
            .and_then(Value::as_object_mut)
        else {
            continue;
        };
        if shape["closed"] == json!(true) {
            definition.insert("additionalProperties".to_owned(), json!(false));
        }
        if let Some(required) = shape.get("required") {
            definition.insert("required".to_owned(), required.clone());
        }
    }
    Ok([("published", published), ("strict", strict)])
}

fn is_hex(value: &str) -> bool {
    value
        .strip_prefix('#')
        .is_some_and(|d| d.len() == 6 && d.chars().all(|c| c.is_ascii_hexdigit()))
}

/// A logo size names an entry of `logo.images`; a theme colour that is not a hex value names a palette entry.
fn brand_yml_references(document: &Value) -> Vec<String> {
    let mut problems = Vec::new();
    let images = &document["logo"]["images"];
    for size in ["small", "medium", "large"] {
        let value = &document["logo"][size];
        let names: Vec<&Value> = match value {
            Value::Null => Vec::new(),
            Value::Object(themes) => themes.values().collect(),
            one => vec![one],
        };
        for name in names {
            if name.as_str().and_then(|n| images.get(n)).is_none() {
                problems.push(format!("logo.{size}: {name} is not in logo.images"));
            }
        }
    }
    let color = &document["color"];
    let palette = color["palette"].as_object();
    for (name, value) in palette.into_iter().flatten() {
        if !value.as_str().is_some_and(is_hex) {
            problems.push(format!("color.palette.{name}: {value} is not #RRGGBB"));
        }
    }
    for key in THEME {
        if let Some(value) = color[key].as_str()
            && !is_hex(value)
            && !palette.is_some_and(|p| p.contains_key(value))
        {
            problems.push(format!(
                "color.{key}: {value} is neither #RRGGBB nor a palette name"
            ));
        }
    }
    problems
}

fn brand_yml_problems(document: &Value) -> Outcome<Vec<String>> {
    if !document.is_object() {
        return Ok(vec!["the document root must be a mapping".to_owned()]);
    }
    let mut problems = Vec::new();
    for (label, schema) in brand_yml_schemas()? {
        let validator = jsonschema::draft202012::new(&schema).map_err(|e| e.to_string())?;
        problems.extend(
            validator
                .iter_errors(document)
                .map(|e| format!("{label} schema: {}: {e}", e.instance_path())),
        );
    }
    problems.extend(brand_yml_references(document));
    Ok(problems)
}

/// The dot paths of a tree's leaves (`colors.light.primary`).
fn leaves(tree: &Value, prefix: &str, out: &mut BTreeSet<String>) {
    for (key, value) in tree.as_object().into_iter().flatten() {
        let path = format!("{prefix}.{key}");
        if value.is_object() {
            leaves(value, &path, out);
        } else {
            out.insert(path);
        }
    }
}

fn colour_problems(colors: &Map<String, Value>) -> Vec<String> {
    let mut problems = Vec::new();
    let flat: BTreeSet<&String> = colors
        .iter()
        .filter(|(_, v)| !v.is_object())
        .map(|(k, _)| k)
        .collect();
    for (key, value) in colors {
        let entries: Vec<(String, &Value)> = match value.as_object() {
            Some(group) => {
                for name in group.keys().filter(|name| flat.contains(name)) {
                    problems.push(format!("colors.{name}: both flat and in group {key}"));
                }
                group
                    .iter()
                    .map(|(n, v)| (format!("{key}.{n}"), v))
                    .collect()
            }
            None => vec![(key.clone(), value)],
        };
        for (name, item) in entries {
            if !item.as_str().is_some_and(is_hex) {
                problems.push(format!("colors.{name}: {item} is not #RRGGBB"));
            }
        }
    }
    let names = |group: &str| {
        let map = colors.get(group).and_then(Value::as_object);
        map.map(|m| m.keys().collect::<BTreeSet<_>>())
    };
    if names("light") != names("dark") {
        problems.push("colors: the light and dark groups must hold the same names".to_owned());
    }
    problems
}

/// `typography` and `motion`: non-empty token objects with the spec's properties only.
fn token_problems(tree: &Value) -> Outcome<Vec<String>> {
    let dimension = Regex::new(r"^-?\d+(?:\.\d+)?(?:px|em|rem)$")?;
    let duration = Regex::new(r"^\d+(?:\.\d+)?ms$")?;
    let matches = |value: &Value, re: &Regex| value.as_str().is_some_and(|v| re.is_match(v));
    let mut problems = Vec::new();
    for (category, allowed) in [
        ("typography", &TYPOGRAPHY_KEYS[..]),
        ("motion", &MOTION_KEYS[..]),
    ] {
        for (name, token) in tree[category].as_object().into_iter().flatten() {
            let Some(token) = token.as_object().filter(|t| !t.is_empty()) else {
                problems.push(format!("{category}.{name}: not a token object"));
                continue;
            };
            for (key, value) in token {
                let good = allowed.contains(&key.as_str())
                    && match key.as_str() {
                        "fontFamily" => value.is_string(),
                        "fontWeight" => value.is_i64(),
                        "fontSize" | "letterSpacing" => matches(value, &dimension),
                        "duration" | "delay" => matches(value, &duration),
                        _ => true,
                    };
                if !good {
                    problems.push(format!("{category}.{name}.{key}: {value} is not allowed"));
                }
            }
        }
    }
    for (category, numbers) in [("rounded", false), ("spacing", true)] {
        for (name, value) in tree[category].as_object().into_iter().flatten() {
            if !(matches(value, &dimension) || numbers && value.is_number()) {
                problems.push(format!("{category}.{name}: {value} is not a dimension"));
            }
        }
    }
    Ok(problems)
}

/// Every `{path}` in `components` names a primitive leaf, or a whole typography or motion token.
fn component_problems(tree: &Value) -> Vec<String> {
    let mut paths = BTreeSet::new();
    for category in ["colors", "rounded", "spacing"] {
        leaves(&tree[category], category, &mut paths);
    }
    for category in ["typography", "motion"] {
        let tokens = tree[category].as_object();
        paths.extend(
            tokens
                .into_iter()
                .flatten()
                .map(|(n, _)| format!("{category}.{n}")),
        );
    }
    let mut problems = Vec::new();
    for (name, props) in tree["components"].as_object().into_iter().flatten() {
        let Some(props) = props.as_object().filter(|p| !p.is_empty()) else {
            problems.push(format!("components.{name}: not a token object"));
            continue;
        };
        for (key, item) in props {
            let Some(text) = item.as_str().filter(|t| t.starts_with('{')) else {
                continue;
            };
            let target = text.strip_prefix('{').and_then(|t| t.strip_suffix('}'));
            if !target.is_some_and(|t| paths.contains(t)) {
                problems.push(format!(
                    "components.{name}.{key}: {text} does not resolve to a token"
                ));
            }
        }
    }
    problems
}

fn section_problems(body: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let mut seen = BTreeSet::new();
    let mut order = Vec::new();
    for heading in body.lines().filter_map(|line| line.strip_prefix("## ")) {
        let heading = heading.trim();
        if !seen.insert(heading) {
            problems.push(format!("body: heading {heading:?} repeated"));
        }
        let known = ALIASES
            .iter()
            .find(|(alias, _)| *alias == heading)
            .map_or(heading, |(_, name)| name);
        order.extend(SECTIONS.iter().position(|s| *s == known));
    }
    if !order.is_sorted() {
        problems.push("body: sections out of the spec's order".to_owned());
    }
    problems
}

fn design_md_problems(text: &str) -> Outcome<Vec<String>> {
    let Some((front, body)) = text
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
    else {
        return Ok(vec!["no YAML front matter at the start".to_owned()]);
    };
    let tree: Value = serde_saphyr::from_str(front)?;
    let mut problems = Vec::new();
    if tree["version"] != json!("alpha") {
        problems.push(format!("version: {} (expected alpha)", tree["version"]));
    }
    if tree["name"].as_str().is_none_or(str::is_empty) {
        problems.push("name: missing".to_owned());
    }
    for key in [
        "colors",
        "typography",
        "rounded",
        "spacing",
        "motion",
        "components",
    ] {
        if tree.get(key).is_some_and(|v| !v.is_object()) {
            problems.push(format!("{key}: not a mapping"));
        }
    }
    if let Some(colors) = tree["colors"].as_object() {
        problems.extend(colour_problems(colors));
    }
    problems.extend(token_problems(&tree)?);
    problems.extend(component_problems(&tree));
    problems.extend(section_problems(body));
    Ok(problems)
}

#[test]
fn brand_yml_export_is_valid_brand_yml() -> Outcome {
    for (name, text) in kits()? {
        let files = brand_yml::render(&parse_brand(&text, None)?);
        for output in files.values() {
            let document: Value = serde_saphyr::from_str(output)?;
            assert_eq!(
                brand_yml_problems(&document)?,
                Vec::<String>::new(),
                "{name}"
            );
        }
        assert!(!files.is_empty(), "{name}");
    }
    Ok(())
}

#[test]
fn design_md_export_follows_the_spec() -> Outcome {
    for (name, text) in kits()? {
        let files = design_md::render(&parse_brand(&text, None)?);
        for output in files.values() {
            assert_eq!(design_md_problems(output)?, Vec::<String>::new(), "{name}");
        }
        assert!(!files.is_empty(), "{name}");
    }
    Ok(())
}

/// The validators can fail: each fault below is reported.
#[test]
fn the_validators_report_faults() -> Outcome {
    for fault in [
        json!({"meta": {"name": 3}}),
        json!({"surprise": {}}),
        json!({"logo": {"images": {}, "small": "gone"}}),
        json!({"color": {"palette": {"ink": "black"}}}),
        json!({"color": {"primary": "nowhere"}}),
    ] {
        assert_ne!(brand_yml_problems(&fault)?, Vec::<String>::new(), "{fault}");
    }
    for fault in [
        "no front matter",
        "---\nversion: beta\nname: x\n---\n",
        "---\nversion: alpha\nname: x\ncolors: {light: {a: '#000000'}}\n---\n",
        "---\nversion: alpha\nname: x\ntypography: {h1: {colour: red}}\n---\n",
        "---\nversion: alpha\nname: x\nspacing: {s: wide}\n---\n",
        "---\nversion: alpha\nname: x\ncomponents: {button: {textColor: '{colors.gone}'}}\n---\n",
        "---\nversion: alpha\nname: x\n---\n## Colors\n## Overview\n",
    ] {
        assert_ne!(design_md_problems(fault)?, Vec::<String>::new(), "{fault}");
    }
    Ok(())
}
