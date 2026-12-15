//! `timeline`, `still` and `animation` against the Python reference: every public function, byte for byte.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;

use brandforge::animation::{
    LOADER_FILE, css, loader, motion_css, prepare, problems, render, still_css, target_tags,
    unguarded_animation, with_style,
};
use brandforge::model::{AnimPart, Animation};
use brandforge::still::{StillError, freeze, static_rules};
use brandforge::timeline::{compile_target, num};
use serde_json::Value;

type TestResult = Result<(), Box<dyn Error>>;

fn vectors() -> Result<Value, Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/parity/animation.json");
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

fn float(value: &Value) -> Result<f64, Box<dyn Error>> {
    Ok(text(value)?.parse()?)
}

/// What Python answered: the text, or `None` where it raised.
fn answer(value: &Value) -> Result<Option<&str>, Box<dyn Error>> {
    if value.get("error").is_some() {
        return Ok(None);
    }
    Ok(Some(text(&value["ok"])?))
}

fn same<E: std::fmt::Debug>(name: &str, expected: &Value, found: Result<String, E>) -> TestResult {
    let shown = format!("{found:?}");
    let found = found.ok();
    assert_eq!(found.as_deref(), answer(expected)?, "{name}: {shown}");
    Ok(())
}

fn animation_of(value: &Value) -> Result<Animation, Box<dyn Error>> {
    Ok(serde_json::from_value(value.clone())?)
}

fn master<'a>(vectors: &'a Value, case: &Value) -> Result<&'a str, Box<dyn Error>> {
    let index = usize::try_from(case["master"].as_u64().ok_or("no master")?)?;
    text(vectors["masters"].get(index).ok_or("no such master")?)
}

#[test]
fn the_loader_file_is_the_same() -> TestResult {
    assert_eq!(LOADER_FILE, text(&vectors()?["loader_file"])?);
    Ok(())
}

#[test]
fn num_matches() -> TestResult {
    let vectors = vectors()?;
    for pair in cases(&vectors, "num")? {
        let value = float(&pair[0])?;
        assert_eq!(num(value), text(&pair[1])?, "{value:e}");
    }
    Ok(())
}

#[test]
fn timelines_match() -> TestResult {
    let vectors = vectors()?;
    for case in cases(&vectors, "compile_target")? {
        let parts = case["parts"]
            .as_array()
            .ok_or("no parts")?
            .iter()
            .map(|part| Ok(serde_json::from_value(part.clone())?))
            .collect::<Result<Vec<AnimPart>, Box<dyn Error>>>()?;
        let refs: Vec<&AnimPart> = parts.iter().collect();
        let own = case["own"]
            .as_array()
            .ok_or("no paint")?
            .iter()
            .map(|pair| Ok((text(&pair[0])?.to_owned(), text(&pair[1])?.to_owned())))
            .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
        let total = float(&case["total"])?;
        let (frames, uses) = compile_target(
            &refs,
            total,
            &own,
            "n",
            case["loop"].as_bool().ok_or("no loop")?,
        );
        let expected = case["result"]["ok"].as_array().ok_or("no result")?;
        assert_eq!(frames, text(&expected[0])?, "{case}");
        let wanted: Vec<&str> = expected[1]
            .as_array()
            .ok_or("no uses")?
            .iter()
            .map(text)
            .collect::<Result<_, _>>()?;
        assert_eq!(uses, wanted, "{case}");
    }
    Ok(())
}

#[test]
fn animations_match() -> TestResult {
    let vectors = vectors()?;
    for case in cases(&vectors, "animations")? {
        let master = master(&vectors, case)?;
        let declared = animation_of(&case["animation"])?;
        let wanted: Vec<&str> = case["problems"]
            .as_array()
            .ok_or("no problems")?
            .iter()
            .map(text)
            .collect::<Result<_, _>>()?;
        assert_eq!(problems(master, &declared), wanted, "{case}");
        if !wanted.is_empty() {
            continue;
        }
        let name = case["animation"].to_string();
        same(
            &name,
            &case["css"],
            Ok::<_, StillError>(css(&declared, master)),
        )?;
        same(
            &name,
            &case["motion_css"],
            Ok::<_, StillError>(motion_css(&declared, master)),
        )?;
        same(&name, &case["still_css"], still_css(&declared, master))?;
        assert_eq!(
            prepare(master, &declared),
            text(&case["prepare"])?,
            "{name}"
        );
        same(&name, &case["render"], render(master, &declared))?;
    }
    Ok(())
}

#[test]
fn styled_masters_match() -> TestResult {
    let vectors = vectors()?;
    for case in cases(&vectors, "styled")? {
        let master = master(&vectors, case)?;
        let declared = animation_of(&case["animation"])?;
        let name = case["animation"].to_string();
        same(
            &name,
            &case["css"],
            Ok::<_, StillError>(css(&declared, master)),
        )?;
        assert_eq!(
            prepare(master, &declared),
            text(&case["prepare"])?,
            "{name}"
        );
        same(&name, &case["render"], render(master, &declared))?;
    }
    Ok(())
}

#[test]
fn stills_match() -> TestResult {
    let vectors = vectors()?;
    let sheets = vectors["still"]["sheets"].as_array().ok_or("no sheets")?;
    let all = vectors["still"]["cases"].as_array().ok_or("no cases")?;
    assert_ne!(all.len(), 0);
    for case in all {
        let index = usize::try_from(case["sheet"].as_u64().ok_or("no sheet")?)?;
        let sheet = text(sheets.get(index).ok_or("no such sheet")?)?;
        let time = float(&case["time"])?;
        let name = format!("{sheet} at {time}");
        same(&name, &case["static"], static_rules(sheet, time))?;
        same(&name, &case["freeze"], freeze(sheet, time))?;
    }
    Ok(())
}

#[test]
fn target_tags_match() -> TestResult {
    let vectors = vectors()?;
    for case in cases(&vectors, "target_tags")? {
        let wanted: Vec<&str> = case["result"]
            .as_array()
            .ok_or("no result")?
            .iter()
            .map(text)
            .collect::<Result<_, _>>()?;
        assert_eq!(
            target_tags(text(&case["text"])?, text(&case["selector"])?),
            wanted,
            "{case}"
        );
    }
    Ok(())
}

#[test]
fn with_style_matches() -> TestResult {
    let vectors = vectors()?;
    for case in cases(&vectors, "with_style")? {
        assert_eq!(
            with_style(text(&case["svg"])?, text(&case["rules"])?),
            text(&case["result"])?,
            "{case}"
        );
    }
    Ok(())
}

#[test]
fn unguarded_animation_matches() -> TestResult {
    let vectors = vectors()?;
    for case in cases(&vectors, "unguarded")? {
        assert_eq!(
            unguarded_animation(text(&case["text"])?),
            case["result"].as_bool().ok_or("no result")?,
            "{case}"
        );
    }
    Ok(())
}

#[test]
fn the_loader_matches() -> TestResult {
    let vectors = vectors()?;
    for case in cases(&vectors, "loader")? {
        let defaults: BTreeMap<String, Vec<String>> =
            serde_json::from_value(case["defaults"].clone())?;
        assert_eq!(loader(&defaults), text(&case["result"])?, "{case}");
    }
    Ok(())
}
