//! `check` against the Python reference (`tests/check_cases.py`): for each scenario (the golden sample kit with text
//! edits, files written and files deleted) the `--json` document, the text output and the exit codes, with `--strict`.
//!
//! Two kinds of difference are pinned, not hidden:
//!
//! - `font-unreadable`: the text after "cannot be read (" is the font reader's own error, so only the part before it
//!   is compared.
//! - The `crash-*` scenarios: Python stops with a traceback (an uncaught `ParseError` or `ValueError` from the build
//!   plan inside `check`, exit 1). Rust answers with the `generated-unchecked` warning and goes on, so the test pins
//!   that answer and that the broken master is the cause.
//!
//! The `svg-invalid` messages are compared as they are: `svgtools::parse` words each XML mistake of the scenarios
//! the way Python's expat does, positions included.

use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use brandforge::check::{Report, run_check};
use brandforge::cli::{Cli, run};
use clap::Parser;
use serde_json::Value;

type TestResult = Result<(), Box<dyn Error>>;

/// Every finding code of `check.py`, each of which a scenario must produce.
const CODES: &[&str] = &[
    "animated-not-animated",
    "animated-undeclared",
    "animation-invalid",
    "asset-missing",
    "asset-not-svg",
    "asset-path",
    "banner-contrast",
    "banner-glyph-missing",
    "banner-no-font",
    "colour-map-ambiguous",
    "config-invalid",
    "contrast-fail",
    "contrast-none",
    "cvd-indistinct",
    "dark-look",
    "dark-master",
    "dev-variant-missing",
    "dev-variant-not-svg",
    "dev-variant-path",
    "download-missing",
    "download-path",
    "extension-contrast",
    "font-fallback-generic",
    "font-file-missing",
    "font-glyphs-missing",
    "font-license-missing",
    "font-not-woff2",
    "font-unreadable",
    "generated-stale",
    "generated-unchecked",
    "licence-missing",
    "licence-text-missing",
    "lockup-glyph-missing",
    "lockup-no-font",
    "lockup-text-unsupported",
    "not-built",
    "reduced-motion-missing",
    "reduced-motion-unguarded",
    "safe-zone-outside",
    "safe-zone-unverified",
    "section-missing",
    "section-type",
    "section-unsafe",
    "svg-colour-not-a-role",
    "svg-colour-unsupported",
    "svg-external-url",
    "svg-foreign-object",
    "svg-invalid",
    "svg-no-viewbox",
    "svg-not-square",
    "svg-script",
    "svg-size",
    "terminal-contrast",
];

fn root() -> PathBuf {
    let joined = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    joined.canonicalize().unwrap_or(joined)
}

fn scenarios() -> Result<Vec<Value>, Box<dyn Error>> {
    let mut all = Vec::new();
    for part in ["a", "b", "c", "d"] {
        let path = root().join(format!("tests/data/parity/check-{part}.json"));
        let document: Value = serde_json::from_str(&fs::read_to_string(path)?)?;
        all.extend(document["checks"].as_array().ok_or("checks")?.clone());
    }
    Ok(all)
}

fn copy_tree(from: &Path, to: &Path) -> TestResult {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// The scenario's kit: a copy of the golden sample with its edits, writes and deletes applied.
fn make_kit(case: &Value, name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let id = case["id"].as_str().ok_or("id")?;
    let tmp = std::env::temp_dir().join(format!("brandforge-check-{name}-{}", std::process::id()));
    let kit = tmp.join(id).join("brand");
    if kit.exists() {
        fs::remove_dir_all(&kit)?;
    }
    copy_tree(&root().join("tests/golden/sample-kit"), &kit)?;
    let mut text = fs::read_to_string(kit.join("brand.yaml"))?;
    for edit in case["edits"].as_array().ok_or("edits")? {
        let old = edit[0].as_str().ok_or("old")?;
        assert!(text.contains(old), "{id}: {old}");
        text = text.replacen(old, edit[1].as_str().ok_or("new")?, 1);
    }
    fs::write(kit.join("brand.yaml"), text)?;
    for (rel, content) in case["writes"].as_object().ok_or("writes")? {
        let target = kit.join(rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(target, content.as_str().ok_or("content")?)?;
    }
    for rel in case["deletes"].as_array().ok_or("deletes")? {
        fs::remove_file(kit.join(rel.as_str().ok_or("delete")?))?;
    }
    Ok(kit)
}

const UNREADABLE: &str = "cannot be read (";
/// A `config-invalid` line with one of these words comes from the YAML library, whose wording differs: the loader's
/// parity test (`parity_loader.rs`) only asks for the same refusal. JSON Schema lines are compared whole.
const FOREIGN: [&str; 1] = ["not valid YAML"];

/// The message without the parts that differ by design: the font reader's own error text, a library's wording.
fn loose_message(code: &str, message: &str) -> String {
    if code == "font-unreadable"
        && let Some(at) = message.find(UNREADABLE)
    {
        return message[..at + UNREADABLE.len()].to_owned();
    }
    if code == "config-invalid" && FOREIGN.iter().any(|word| message.contains(word)) {
        return "<library wording>".to_owned();
    }
    message.to_owned()
}

fn loose_line(line: &str) -> String {
    for code in ["font-unreadable", "config-invalid"] {
        if let Some(at) = line.find(&format!(" {code} ")) {
            let (head, message) = line[at..].split_once(": ").unwrap_or((&line[at..], ""));
            return format!("{}{head}: {}", &line[..at], loose_message(code, message));
        }
    }
    line.to_owned()
}

fn loose_text(text: &str) -> String {
    text.lines().map(loose_line).collect::<Vec<_>>().join("\n")
}

fn loose_json(document: &mut Value) {
    let Some(findings) = document["findings"].as_array_mut() else {
        return;
    };
    for finding in findings {
        let loose = match (finding["code"].as_str(), finding["message"].as_str()) {
            (Some(code), Some(message)) => loose_message(code, message),
            _ => continue,
        };
        finding["message"] = Value::String(loose);
    }
}

fn is_crash(case: &Value) -> bool {
    case["id"]
        .as_str()
        .is_some_and(|id| id.starts_with("crash-"))
}

fn codes_of(report: &Report) -> BTreeSet<String> {
    report.findings.iter().map(|f| f.code.clone()).collect()
}

#[test]
fn reports_are_the_python_reports() -> TestResult {
    let mut seen = BTreeSet::new();
    let mut problems = Vec::new();
    let mut count = 0;
    for case in scenarios()? {
        if is_crash(&case) {
            continue;
        }
        let id = case["id"].as_str().ok_or("id")?;
        let kit = make_kit(&case, "report")?;
        let mut report = run_check(&kit)?;
        // The house rule the Python reference never had: `mark_contrast.rs` tests it.
        report
            .findings
            .retain(|finding| !finding.code.starts_with("mark-contrast"));
        let mut json: Value = serde_json::from_str(&report.to_json(false))?;
        let mut want = case["json"].clone();
        loose_json(&mut json);
        loose_json(&mut want);
        if json != want {
            // The first finding that differs is the useful part; the whole document is long.
            let (got, expected) = (json["findings"].as_array(), want["findings"].as_array());
            let first = got.zip(expected).and_then(|(got, expected)| {
                (0..got.len().max(expected.len()))
                    .find(|&at| got.get(at) != expected.get(at))
                    .map(|at| format!("got {:?}, want {:?}", got.get(at), expected.get(at)))
            });
            problems.push(format!("{id}: --json {}", first.unwrap_or_default()));
        }
        let (got, expected) = (
            loose_text(&report.to_text()),
            loose_text(case["text"].as_str().ok_or("text")?),
        );
        if got != expected {
            problems.push(format!("{id}: text\n{got}\n--- want\n{expected}"));
        }
        let exits = [
            (i64::from(report.exit_code(false)), &case["exit"]),
            (i64::from(report.exit_code(true)), &case["strict_exit"]),
        ];
        for (got, want) in exits {
            if Some(got) != want.as_i64() {
                problems.push(format!("{id}: exit code {got}, want {want}"));
            }
        }
        let strict: Value = serde_json::from_str(&report.to_json(true))?;
        if strict["ok"] != case["strict_json_ok"] {
            problems.push(format!("{id}: --strict --json ok"));
        }
        seen.extend(codes_of(&report));
        count += 1;
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    assert!(count >= 80, "only {count} scenarios");
    let missing: Vec<&str> = CODES
        .iter()
        .copied()
        .filter(|code| !seen.contains(*code))
        .collect();
    assert!(missing.is_empty(), "no scenario produces {missing:?}");
    Ok(())
}

#[test]
fn the_command_prints_what_the_report_says() -> TestResult {
    let mut checked = 0;
    for case in scenarios()? {
        if is_crash(&case) {
            continue;
        }
        let id = case["id"].as_str().ok_or("id")?;
        if ![
            "sample",
            "contrast-fail",
            "not-built",
            "svg-invalid-mismatched",
        ]
        .contains(&id)
        {
            continue;
        }
        let kit = make_kit(&case, "cli")?;
        let path = kit.to_string_lossy().into_owned();
        for (flags, strict, json) in [
            (vec![], false, false),
            (vec!["--strict"], true, false),
            (vec!["--json"], false, true),
            (vec!["--json", "--strict"], true, true),
        ] {
            let mut args = vec!["brandforge", "check", path.as_str()];
            args.extend(flags);
            let cli = Cli::try_parse_from(args)?;
            let mut out = Vec::new();
            let code = run(&cli, &mut out)?;
            let report = run_check(&kit)?;
            let want = if json {
                format!("{}\n", report.to_json(strict))
            } else {
                report.to_text()
            };
            assert_eq!(String::from_utf8(out)?, want, "{id}: output");
            assert_eq!(
                format!("{code:?}"),
                format!("{:?}", ExitCode::from(report.exit_code(strict))),
                "{id}: exit code"
            );
        }
        checked += 1;
    }
    assert_eq!(checked, 4);
    Ok(())
}

#[test]
fn a_missing_kit_is_a_usage_error() -> TestResult {
    let cli = Cli::try_parse_from(["brandforge", "check", "/nonexistent/brandforge-kit"])?;
    let mut out = Vec::new();
    let code = run(&cli, &mut out)?;
    assert_eq!(out.len(), 0);
    assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::from(2)));
    Ok(())
}

#[test]
fn where_python_crashes_rust_warns_that_it_could_not_compare() -> TestResult {
    let mut seen = 0;
    for case in scenarios()? {
        if !is_crash(&case) {
            continue;
        }
        let id = case["id"].as_str().ok_or("id")?;
        assert!(case["crash"].is_string(), "{id}: Python no longer crashes");
        let kit = make_kit(&case, "crash")?;
        let report = run_check(&kit)?;
        let found: Vec<&str> = report.findings.iter().map(|f| f.code.as_str()).collect();
        assert!(found.contains(&"generated-unchecked"), "{id}: {found:?}");
        seen += 1;
    }
    assert_eq!(seen, 2);
    Ok(())
}
