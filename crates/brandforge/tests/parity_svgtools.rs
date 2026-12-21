//! `svgtools` against the Python reference: every public function, byte for byte and to the bit.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;

use brandforge::svgtools::{
    COLOUR_PROPS, Element, Extent, SAFE_TOLERANCE, SvgError, TILE_COVER, compose_on_background,
    has_reduced_motion_block, inner_and_box, is_animated, local, measure_extent, normalise_hex,
    parse, path_points, recolour, scan_safety, tile_fill, to_mono, unsupported_colours,
    used_colours, view_box, with_dark_style,
};
use serde_json::{Value, json};

type TestResult = Result<(), Box<dyn Error>>;

fn vectors() -> Result<Value, Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/parity/svg.json");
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

/// Python's `repr` of a float, for the values the vectors hold.
fn number(value: f64) -> String {
    let short = format!("{value:e}");
    match short.split_once('e') {
        Some((mantissa, exponent)) => match exponent.parse::<i32>() {
            Ok(power) if !(-4..16).contains(&power) => {
                let sign = if power < 0 { '-' } else { '+' };
                format!("{mantissa}e{sign}{:02}", power.unsigned_abs())
            }
            _ => format!("{value:?}"),
        },
        None => format!("{value:?}"),
    }
}

fn outcome<T: serde::Serialize, E: ToString>(result: Result<T, E>) -> Value {
    match result {
        Ok(value) => json!({"ok": value}),
        Err(error) => json!({"error": error.to_string()}),
    }
}

/// An error of [`parse`] as the vectors name it.
fn svg_outcome<T: serde::Serialize>(result: Result<T, SvgError>) -> Value {
    match result {
        Err(SvgError::Xml(_)) => json!({"error": "xml"}),
        Err(SvgError::Entities) => json!({"error": "entities"}),
        other => outcome(other),
    }
}

/// The expected `ok` or `error` of a case, without its inputs.
fn expected(case: &Value) -> Value {
    match case.get("ok") {
        Some(value) => json!({"ok": value}),
        None => json!({"error": case["error"]}),
    }
}

fn tree(element: &Element) -> Value {
    json!([
        element.tag,
        element.attributes,
        element.children.iter().map(tree).collect::<Vec<_>>()
    ])
}

#[test]
fn constants_and_names() -> TestResult {
    let vectors = vectors()?;
    assert_eq!(number(SAFE_TOLERANCE), text(&vectors["safe_tolerance"])?);
    assert_eq!(number(TILE_COVER), text(&vectors["tile_cover"])?);
    assert_eq!(COLOUR_PROPS, text(&vectors["colour_props"])?);
    for case in cases(&vectors, "normalise_hex")? {
        assert_eq!(normalise_hex(text(&case[0])?), text(&case[1])?, "{case}");
    }
    for case in cases(&vectors, "local")? {
        assert_eq!(local(text(&case[0])?), text(&case[1])?, "{case}");
    }
    Ok(())
}

#[test]
fn text_functions() -> TestResult {
    let vectors = vectors()?;
    let mapping: BTreeMap<String, String> = serde_json::from_value(vectors["mapping"].clone())?;
    for case in cases(&vectors, "texts")? {
        let source = text(&case["text"])?;
        let issues: Vec<(&str, String)> = scan_safety(source)
            .into_iter()
            .map(|issue| (issue.code, issue.message))
            .collect();
        assert_eq!(json!(issues), case["scan_safety"], "{source:?}");
        assert_eq!(
            json!(is_animated(source)),
            case["is_animated"],
            "{source:?}"
        );
        assert_eq!(
            json!(has_reduced_motion_block(source)),
            case["has_reduced_motion_block"],
            "{source:?}"
        );
        assert_eq!(
            json!(used_colours(source)),
            case["used_colours"],
            "{source:?}"
        );
        assert_eq!(
            json!(unsupported_colours(source)),
            case["unsupported_colours"],
            "{source:?}"
        );
        assert_eq!(
            recolour(source, &mapping),
            text(&case["recolour"])?,
            "{source:?}"
        );
        assert_eq!(to_mono(source), text(&case["to_mono"])?, "{source:?}");
        assert_eq!(
            with_dark_style(source, &mapping),
            text(&case["with_dark_style"])?,
            "{source:?}"
        );
    }
    Ok(())
}

#[test]
fn parsed_documents() -> TestResult {
    let vectors = vectors()?;
    for case in cases(&vectors, "parse")? {
        let source = text(&case["text"])?;
        let found = svg_outcome(parse(source).map(|root| tree(&root)));
        assert_eq!(found, expected(case), "{source:?}");
    }
    for case in cases(&vectors, "view_box")? {
        let raw = text(&case[0])?;
        let root = parse(&format!("<svg viewBox=\"{raw}\"/>"))?;
        let found = view_box(&root).map(|view| view.map(number));
        assert_eq!(json!(found), case[1], "{raw:?}");
    }
    Ok(())
}

#[test]
fn composed_masters() -> TestResult {
    let vectors = vectors()?;
    for case in cases(&vectors, "inner_and_box")? {
        let source = text(&case["text"])?;
        assert_eq!(
            svg_outcome(inner_and_box(source)),
            expected(case),
            "{source:?}"
        );
    }
    for case in cases(&vectors, "compose")? {
        let source = text(&case["text"])?;
        let found = compose_on_background(
            source,
            text(&case["background"])?,
            text(&case["scale"])?.parse()?,
            serde_json::from_value(case["size"].clone())?,
        );
        assert_eq!(svg_outcome(found), expected(case), "{source:?}");
    }
    Ok(())
}

#[test]
fn paths() -> TestResult {
    let vectors = vectors()?;
    for case in cases(&vectors, "path_points")? {
        let data = text(&case["d"])?;
        let points = path_points(data).map(|points| {
            points
                .into_iter()
                .map(|(x, y)| [number(x), number(y)])
                .collect::<Vec<_>>()
        });
        assert_eq!(outcome(points), expected(case), "{data:?}");
    }
    Ok(())
}

#[test]
fn extents() -> TestResult {
    let vectors = vectors()?;
    for case in cases(&vectors, "measure_extent")? {
        let source = text(&case["text"])?;
        let found = measure_extent(&parse(source)?).map(|e| {
            json!({
                "centre": [number(e.centre.0), number(e.centre.1)],
                "reach": number(e.reach),
                "unverified": e.unverified,
            })
        });
        assert_eq!(json!({"ok": found}), expected(case), "{source:?}");
    }
    for case in cases(&vectors, "extent")? {
        let input: Vec<String> = serde_json::from_value(case["input"].clone())?;
        let [x, y, cx, cy, radius, pad]: [f64; 6] = input
            .iter()
            .map(|v| v.parse())
            .collect::<Result<Vec<f64>, _>>()?
            .try_into()
            .map_err(|_| "six numbers")?;
        let mut point = Extent::new((cx, cy));
        point.point(x, y, pad);
        assert_eq!(number(point.reach), text(&case["point"])?, "{case}");
        let mut disc = Extent::new((cx, cy));
        disc.disc(x, y, radius, pad);
        assert_eq!(number(disc.reach), text(&case["disc"])?, "{case}");
    }
    for case in cases(&vectors, "tile_fill")? {
        let source = text(&case["text"])?;
        assert_eq!(
            json!({"ok": tile_fill(&parse(source)?)}),
            expected(case),
            "{source:?}"
        );
    }
    Ok(())
}

/// Compact arc flags (`a1 1 0 011 1`, as minifiers write them) read like the spaced form.
#[test]
fn compact_arc_flags() {
    let spaced = path_points("M0 0a1 1 0 0 1 1 1");
    assert!(spaced.is_ok());
    for compact in [
        "M0 0a1 1 0 011 1",
        "M0 0a1 1 0 01 1 1",
        "M0 0a1 1 0 0 11 1",
        "M0 0a1,1,0,0,1,1,1",
    ] {
        assert_eq!(path_points(compact), spaced, "{compact}");
    }
    // A second arc after the first keeps counting flags from its own start.
    assert_eq!(
        path_points("M0 0a1 1 0 011 1 1 1 0 011 1"),
        path_points("M0 0a1 1 0 0 1 1 1 1 1 0 0 1 1 1")
    );
}

/// A number after `Z` is a bad path (a listed finding of `measure_extent`), never a panic.
#[test]
fn number_after_close_is_an_error() -> TestResult {
    assert!(path_points("M0 0 Z 5 5").is_err());
    let root = parse(r#"<svg viewBox="0 0 100 100"><path d="M0 0 Z 5 5"/></svg>"#)?;
    let extent = measure_extent(&root).ok_or("has a viewBox")?;
    assert_eq!(extent.unverified.len(), 1);
    Ok(())
}

/// A self-closing root and `<svg` inside a comment both compose and take the dark style.
#[test]
fn root_forms_of_the_svg_element() -> TestResult {
    let mapping = BTreeMap::from([("#112233".to_owned(), "#AABBCC".to_owned())]);
    let empty = r##"<svg viewBox="0 0 4 4" fill="#112233"/>"##;
    let dark = with_dark_style(empty, &mapping);
    assert!(
        dark.starts_with(r##"<svg viewBox="0 0 4 4" fill="#112233"><style>"##),
        "{dark}"
    );
    assert!(dark.ends_with("</style></svg>"), "{dark}");
    parse(&dark)?;

    let commented =
        r##"<!-- <svg viewBox="9 9 9 9"> --><svg viewBox="0 0 4 4"><rect fill="#112233"/></svg>"##;
    let dark = with_dark_style(commented, &mapping);
    assert!(
        dark.contains(r#"<svg viewBox="0 0 4 4"><style>"#) && dark.starts_with("<!-- <svg"),
        "{dark}"
    );
    parse(&dark)?;

    let (inner, view) = inner_and_box(&dark)?;
    assert!(inner.ends_with("<rect fill=\"#112233\"/>"), "{inner}");
    assert_eq!(view, "0 0 4 4");
    Ok(())
}
