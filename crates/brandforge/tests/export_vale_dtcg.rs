//! The `vale` and `dtcg` exports against their specs, and the real `vale` and `design.md` linters.
//!
//! Vale 3 rule files (<https://vale.sh/docs/topics/styles>): the keys each `extends` needs, and patterns that
//! compile. DTCG 2025.10 (<https://www.designtokens.org/tr/2025.10/format/>): the parts brandforge writes, that is
//! color, dimension, duration, number and fontFamily tokens. The real-tool tests pass without running when the tool
//! is not installed, unless `BRANDFORGE_REQUIRE_TOOLS` is set (CI sets it).

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use brandforge::exporters::{design_md, dtcg, vale};
use brandforge::load::parse_brand;
use regex::Regex;
use serde_json::{Map, Value, json};

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

const REQUIRE_TOOLS: &str = "BRANDFORGE_REQUIRE_TOOLS";
const LEVELS: [&str; 3] = ["suggestion", "warning", "error"];
const COLOUR_SPACES: [&str; 12] = [
    "srgb",
    "srgb-linear",
    "hsl",
    "hwb",
    "lab",
    "lch",
    "oklab",
    "oklch",
    "display-p3",
    "a98-rgb",
    "prophoto-rgb",
    "rec2020",
];

/// The brand kits of the export vectors: the sample, one with every branch, a bare one.
fn kits() -> Outcome<Vec<(String, String)>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/parity/export.json");
    let vectors: Value = serde_json::from_str(&fs::read_to_string(path)?)?;
    let cases = vectors["cases"].as_object().ok_or("no cases")?;
    cases
        .iter()
        .map(|(name, case)| {
            let text = case["brand_yaml"].as_str().ok_or("no brand_yaml")?;
            Ok((name.clone(), text.to_owned()))
        })
        .collect()
}

/// The patterns of a substitution or existence rule, or `None` when the rule lacks what its `extends` needs.
fn vale_patterns(rule: &Value) -> Option<Vec<&str>> {
    let text = |v: &Value| v.as_str().is_some_and(|s| !s.is_empty());
    match rule["extends"].as_str()? {
        "substitution" => {
            let swap = rule["swap"].as_object().filter(|m| !m.is_empty())?;
            swap.iter()
                .all(|(k, v)| !k.is_empty() && text(v))
                .then(|| swap.keys().map(String::as_str).collect())
        }
        "existence" => {
            let tokens = rule["tokens"].as_array().filter(|a| !a.is_empty())?;
            tokens
                .iter()
                .map(|v| v.as_str().filter(|_| text(v)))
                .collect()
        }
        _ => None,
    }
}

fn vale_rule_problems(yaml: &str) -> Vec<String> {
    let Ok(rule) = serde_saphyr::from_str::<Value>(yaml) else {
        return vec!["not YAML".to_owned()];
    };
    let mut problems = Vec::new();
    if !rule["level"].as_str().is_some_and(|l| LEVELS.contains(&l)) {
        problems.push(format!("level: {}", rule["level"]));
    }
    if rule["message"].as_str().is_none_or(str::is_empty) {
        problems.push("message: missing".to_owned());
    }
    if rule.get("ignorecase").is_some_and(|v| !v.is_boolean()) {
        problems.push("ignorecase: not a boolean".to_owned());
    }
    let Some(patterns) = vale_patterns(&rule) else {
        problems.push(format!(
            "extends {}: missing or wrong keys",
            rule["extends"]
        ));
        return problems;
    };
    for pattern in patterns {
        if let Err(error) = Regex::new(pattern) {
            problems.push(format!("pattern {pattern:?}: {error}"));
        }
    }
    problems
}

/// A rule file by its keys; a vocabulary (`accept.txt`) by one compiling pattern per line.
fn vale_problems(path: &str, text: &str) -> Vec<String> {
    let found = match Path::new(path).extension().and_then(|e| e.to_str()) {
        Some("yml") => vale_rule_problems(text),
        Some("txt") => text
            .lines()
            .filter(|line| line.is_empty() || Regex::new(line).is_err())
            .map(|line| format!("vocabulary line {line:?}"))
            .collect(),
        _ => vec!["not a Vale file".to_owned()],
    };
    found.into_iter().map(|p| format!("{path}: {p}")).collect()
}

fn colour_problems(value: &Value) -> Vec<String> {
    let Some(value) = value.as_object() else {
        return vec!["a color $value must be an object".to_owned()];
    };
    let unit = |v: &Value| v.as_f64().is_some_and(|n| (0.0..=1.0).contains(&n));
    let mut problems = Vec::new();
    let space = value.get("colorSpace").and_then(Value::as_str);
    if !space.is_some_and(|s| COLOUR_SPACES.contains(&s)) {
        problems.push(format!("unknown colorSpace {space:?}"));
    }
    match value.get("components").and_then(Value::as_array) {
        Some(parts) if parts.len() == 3 => {
            // The ranges differ per colour space; brandforge writes sRGB only.
            if !parts.iter().all(unit) {
                problems.push("components must be numbers in 0..1".to_owned());
            }
        }
        _ => problems.push("components must be a list of 3".to_owned()),
    }
    if let Some(hex) = value.get("hex") {
        let good = hex.as_str().and_then(|h| h.strip_prefix('#'));
        if !good.is_some_and(|h| h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit())) {
            problems.push("hex must be #RRGGBB".to_owned());
        }
    }
    if value.get("alpha").is_some_and(|a| !unit(a)) {
        problems.push("alpha must be 0..1".to_owned());
    }
    problems
}

fn value_problems(kind: &str, value: &Value) -> Vec<String> {
    let measure = |units: [&str; 2]| {
        value["value"].is_number() && value["unit"].as_str().is_some_and(|u| units.contains(&u))
    };
    let name = |v: &Value| v.as_str().is_some_and(|s| !s.is_empty());
    let good = match kind {
        "color" => return colour_problems(value),
        "dimension" => measure(["px", "rem"]),
        "duration" => measure(["ms", "s"]),
        "number" => value.is_number(),
        "fontFamily" => {
            name(value)
                || value
                    .as_array()
                    .is_some_and(|a| !a.is_empty() && a.iter().all(name))
        }
        _ => return vec![format!("unsupported $type {kind:?}")],
    };
    if good {
        Vec::new()
    } else {
        vec![format!("not a {kind} $value: {value}")]
    }
}

fn group_problems(node: &Map<String, Value>, inherited: Option<&str>, path: &str) -> Vec<String> {
    let own = node.get("$type").and_then(Value::as_str).or(inherited);
    let mut problems = Vec::new();
    for (key, child) in node {
        let here = if path.is_empty() {
            key.clone()
        } else {
            format!("{path}.{key}")
        };
        if key.starts_with('$') {
            if key == "$extensions" && !child.is_object() {
                problems.push(format!("{here}: must be an object"));
            }
            continue;
        }
        if key.contains(['{', '}', '.']) {
            problems.push(format!("{here}: names must not contain braces or dots"));
        }
        let Some(child) = child.as_object() else {
            problems.push(format!("{here}: neither a token nor a group"));
            continue;
        };
        let Some(value) = child.get("$value") else {
            problems.extend(group_problems(child, own, &here));
            continue;
        };
        let found = match child.get("$type").and_then(Value::as_str).or(own) {
            Some(kind) => value_problems(kind, value),
            None => vec!["the token has no $type (own or inherited)".to_owned()],
        };
        problems.extend(found.into_iter().map(|p| format!("{here}: {p}")));
        if child.keys().any(|k| !k.starts_with('$')) {
            problems.push(format!("{here}: a token must not hold other members"));
        }
    }
    problems
}

fn dtcg_problems(document: &Value) -> Vec<String> {
    document.as_object().map_or_else(
        || vec!["the document root must be an object".to_owned()],
        |root| group_problems(root, None, ""),
    )
}

#[test]
fn vale_export_follows_the_vale_rule_format() -> Outcome {
    let mut checked = 0;
    for (name, text) in kits()? {
        for (path, output) in vale::render(&parse_brand(&text, None)?) {
            assert_eq!(vale_problems(path, &output), Vec::<String>::new(), "{name}");
            checked += 1;
        }
    }
    assert!(checked > 0, "no kit has a voice");
    Ok(())
}

#[test]
fn dtcg_export_follows_the_format() -> Outcome {
    for (name, text) in kits()? {
        let files = dtcg(&parse_brand(&text, None)?);
        assert!(!files.is_empty(), "{name}");
        for output in files.values() {
            let document: Value = serde_json::from_str(output)?;
            assert_eq!(dtcg_problems(&document), Vec::<String>::new(), "{name}");
        }
    }
    Ok(())
}

/// The validators can fail: each fault below is reported.
#[test]
fn the_validators_report_faults() {
    for fault in [
        "extends: substitution\nlevel: error\nmessage: m\nswap: {}\n",
        "extends: existence\nlevel: loud\nmessage: m\ntokens: [a]\n",
        "extends: existence\nlevel: error\nmessage: m\ntokens: ['(']\n",
        "extends: spelling\nlevel: error\nmessage: m\n",
    ] {
        assert_ne!(
            vale_problems("a.yml", fault),
            Vec::<String>::new(),
            "{fault}"
        );
    }
    assert_ne!(vale_problems("accept.txt", "(\n"), Vec::<String>::new());
    for fault in [
        json!([]),
        json!({"a.b": {}}),
        json!({"a": 1}),
        json!({"a": {"$value": 1}}),
        json!({"a": {"$type": "shadow", "$value": 1}}),
        json!({"a": {"$type": "dimension", "$value": {"value": 1, "unit": "em"}}}),
        json!({"a": {"$type": "color", "$value": "#000000"}}),
        json!({"a": {"$type": "color", "$value": {"colorSpace": "srgb", "components": [0, 0, 2]}}}),
        json!({"a": {"$type": "number", "$value": 1, "b": {}}}),
    ] {
        assert_ne!(dtcg_problems(&fault), Vec::<String>::new(), "{fault}");
    }
}

/// The first of `names` on `PATH`; `None` passes the test unless CI requires the tools.
fn tool(names: &[&str]) -> Outcome<Option<PathBuf>> {
    let dirs = std::env::var_os("PATH").unwrap_or_default();
    let found = names.iter().find_map(|name| {
        std::env::split_paths(&dirs)
            .map(|dir| dir.join(name))
            .find(|path| path.is_file())
    });
    if found.is_none() && std::env::var_os(REQUIRE_TOOLS).is_some() {
        return Err(format!("{names:?} not installed and {REQUIRE_TOOLS} is set").into());
    }
    Ok(found)
}

/// An empty directory of this test under Cargo's temporary folder.
fn scratch(name: &str) -> Outcome<PathBuf> {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir)?;
    }
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn sample() -> Outcome<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/templates/init/brand.yaml");
    Ok(fs::read_to_string(path)?)
}

#[test]
fn real_vale_reports_a_banned_word_as_an_error() -> Outcome {
    let Some(binary) = tool(&["vale"])? else {
        return Ok(());
    };
    let dir = scratch("vale")?;
    for (path, text) in vale::render(&parse_brand(&sample()?, None)?) {
        let target = dir.join(path);
        fs::create_dir_all(target.parent().ok_or("no parent")?)?;
        fs::write(target, text)?;
    }
    let styles = dir.join("generated/vale");
    let ini = format!(
        "StylesPath = {}\nMinAlertLevel = suggestion\nVocab = Brand\n\n[*.md]\nBasedOnStyles = Brand\n",
        styles.display()
    );
    fs::write(dir.join(".vale.ini"), ini)?;
    let copy = "We utilize plain tools for real synergy.\n\nНе треба юзати це.\n";
    fs::write(dir.join("copy.md"), copy)?;
    let done = Command::new(binary)
        .args(["--config", ".vale.ini", "--output", "JSON", "copy.md"])
        .current_dir(&dir)
        .output()?;
    let out = String::from_utf8_lossy(&done.stdout);
    let err = String::from_utf8_lossy(&done.stderr);
    assert_eq!(done.status.code(), Some(1), "{out}{err}");
    let report: Value = serde_json::from_str(&out)?;
    let alerts: Vec<&Value> = report
        .as_object()
        .into_iter()
        .flat_map(Map::values)
        .filter_map(Value::as_array)
        .flatten()
        .collect();
    for check in ["Brand.Banned", "Brand.BannedWords"] {
        let found = |a: &&Value| a["Check"] == check && a["Severity"] == "error";
        assert!(alerts.iter().any(found), "{check}: {out}");
    }
    // One Latin and one Cyrillic word.
    for word in ["utilize", "юзати"] {
        let found = |a: &&Value| a["Message"].as_str().is_some_and(|m| m.contains(word));
        assert!(alerts.iter().any(found), "{word}: {out}");
    }
    Ok(())
}

#[test]
fn real_design_md_lint_finds_no_errors() -> Outcome {
    let Some(binary) = tool(&["design.md", "designmd"])? else {
        return Ok(());
    };
    let dir = scratch("design-md")?;
    let files = design_md::render(&parse_brand(&sample()?, None)?);
    let text = files.values().next().ok_or("no DESIGN.md")?;
    fs::write(dir.join("DESIGN.md"), text)?;
    let done = Command::new(binary)
        .args(["lint", "--format", "json", "DESIGN.md"])
        .current_dir(&dir)
        .output()?;
    let out = String::from_utf8_lossy(&done.stdout);
    let err = String::from_utf8_lossy(&done.stderr);
    assert!(done.status.success(), "{out}{err}");
    let report: Value = serde_json::from_str(&out)?;
    assert_eq!(report["summary"]["errors"], 0, "{out}");
    Ok(())
}
