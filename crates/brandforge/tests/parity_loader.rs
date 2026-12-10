//! The loader and the `resolve` command read a kit as the Python tool does (vectors: `tests/loader_cases.py`).

#![allow(clippy::unwrap_used, reason = "test file")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use brandforge::load::load_brand;
use serde_json::Value;

const VECTORS: &str = include_str!("../../../tests/data/parity/loader.json");

/// A scratch repository holding the files of one case; removed on drop.
struct Repo(PathBuf);

impl Repo {
    fn new(name: &str, files: &Value) -> Self {
        let root = std::env::temp_dir().join(format!("brandforge-{}-{name}", std::process::id()));
        fs::create_dir_all(root.join(".git")).unwrap();
        for (file, text) in files.as_object().unwrap() {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text.as_str().unwrap()).unwrap();
        }
        Self(fs::canonicalize(root).unwrap())
    }

    fn kit(&self) -> PathBuf {
        self.0.join("app/brand")
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Drop nulls and compare numbers by value, so `1` and `1.0` are the same.
fn comparable(value: &Value) -> Value {
    match value {
        Value::Object(map) => map
            .iter()
            .filter(|(_, v)| !v.is_null())
            .map(|(k, v)| (k.clone(), comparable(v)))
            .collect::<serde_json::Map<_, _>>()
            .into(),
        Value::Array(list) => list.iter().map(comparable).collect::<Vec<_>>().into(),
        Value::Number(number) => number.as_f64().map_or(Value::Null, Value::from),
        other => other.clone(),
    }
}

#[test]
fn kits_load_as_in_python() {
    let vectors: Value = serde_json::from_str(VECTORS).unwrap();
    let foreign: Vec<&str> = vectors["foreign"]
        .as_array()
        .unwrap()
        .iter()
        .map(|word| word.as_str().unwrap())
        .collect();
    let mut wrong = Vec::new();
    for case in vectors["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let repo = Repo::new(name, &case["files"]);
        let root = repo.0.display().to_string();
        match (load_brand(&repo.kit()), case.get("brand")) {
            (Ok(brand), Some(expected)) => {
                let got = comparable(&serde_json::to_value(&brand).unwrap());
                if got != comparable(expected) {
                    wrong.push(format!("{name}: loaded\n{got}\nexpected\n{expected}"));
                }
            }
            (Err(error), None) => {
                let expected: Vec<&str> = case["errors"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|line| line.as_str().unwrap())
                    .collect();
                let worded_elsewhere = expected
                    .iter()
                    .any(|line| foreign.iter().any(|word| line.contains(word)));
                let got: Vec<String> = error
                    .problems
                    .iter()
                    .map(|line| line.replace(&root, "<root>"))
                    .collect();
                if !worded_elsewhere && got != expected {
                    wrong.push(format!(
                        "{name}: refused with {got:?}, expected {expected:?}"
                    ));
                }
            }
            (got, _) => wrong.push(format!("{name}: wrong verdict: {got:?}")),
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

fn resolve(kit: &Path, args: &[&str]) -> (Option<i32>, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_brandforge"))
        .arg("resolve")
        .args(args)
        .arg("--dir")
        .arg(kit)
        .output()
        .unwrap();
    (
        output.status.code(),
        String::from_utf8(output.stdout).unwrap(),
    )
}

#[test]
fn resolve_command_reports_the_asset() {
    let vectors: Value = serde_json::from_str(VECTORS).unwrap();
    let minimal = &vectors["cases"][0];
    assert_eq!(minimal["name"], "minimal");
    let repo = Repo::new("resolve", &minimal["files"]);
    let kit = repo.kit();
    let mark = kit.join("mark.svg").display().to_string();
    assert_eq!(
        resolve(&kit, &["mark", "64", "light"]),
        (Some(0), format!("{mark}\n"))
    );
    assert_eq!(
        resolve(&kit, &["still", "64", "sepia", "--json"]),
        (
            Some(0),
            format!(
                "{{\"schema_version\": 1, \"path\": \"{mark}\", \"form\": \"mark\", \"id\": \"mark\"}}\n"
            )
        )
    );
    assert_eq!(
        resolve(&kit, &["maskable", "64", "dark", "--json"]),
        (
            Some(1),
            "{\"schema_version\": 1, \"path\": null}\n".to_owned()
        )
    );
    assert_eq!(resolve(&kit, &["mark", "0", "dark"]).0, Some(2));
    assert_eq!(resolve(&repo.0, &["mark", "64", "dark"]).0, Some(2));
}
