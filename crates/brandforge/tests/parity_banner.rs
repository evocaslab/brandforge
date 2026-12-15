//! `fonts`, `glyphs`, `banner` and `lockup` against the Python reference: text byte for byte, numbers to the bit.
#![allow(clippy::unwrap_used, reason = "test file")]

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use brandforge::banner::{self, Face};
use brandforge::fonts;
use brandforge::glyphs;
use brandforge::lockup;
use brandforge::model::{Brand, FontFile, Theme};
use serde_json::{Value, json};

type TestResult = Result<(), Box<dyn Error>>;

fn root() -> PathBuf {
    let joined = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    joined.canonicalize().unwrap_or(joined)
}

fn vectors(name: &str) -> Result<Value, Box<dyn Error>> {
    let path = root().join(format!("tests/data/parity/{name}.json"));
    Ok(serde_json::from_str(&fs::read_to_string(path)?)?)
}

fn list<'a>(value: &'a Value, name: &str) -> Result<&'a Vec<Value>, Box<dyn Error>> {
    let found = value[name].as_array().ok_or("no such vector list")?;
    assert!(!found.is_empty(), "{name}");
    Ok(found)
}

fn text(value: &Value) -> Result<&str, Box<dyn Error>> {
    Ok(value.as_str().ok_or("not a string")?)
}

fn number(value: &Value) -> Result<f64, Box<dyn Error>> {
    Ok(value.as_f64().ok_or("not a number")?)
}

/// The kit directory and brand a vector names (the kit's brand.yaml with the vector's text edits).
fn brand_of(vectors: &Value, id: &str) -> Result<(PathBuf, Brand), Box<dyn Error>> {
    let spec = &vectors["brands"][id];
    let kit = root().join(text(&vectors["kits"][text(&spec["kit"])?])?);
    let mut yaml = fs::read_to_string(kit.join("brand.yaml"))?;
    for edit in spec["edits"].as_array().ok_or("edits")? {
        yaml = yaml.replace(text(&edit[0])?, text(&edit[1])?);
    }
    Ok((kit.clone(), brand::parse(&yaml, &kit)?))
}

mod brand {
    use std::path::Path;

    use brandforge::load::{ConfigError, parse_brand};
    use brandforge::model::Brand;

    pub fn parse(yaml: &str, kit: &Path) -> Result<Brand, ConfigError> {
        parse_brand(yaml, Some(&kit.join("brand.yaml")))
    }
}

/// A path relative to the repository root, as the vectors write it.
fn rel(path: &Path) -> Option<String> {
    let base = root().canonicalize().ok()?;
    let full = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    Some(full.strip_prefix(base).ok()?.to_string_lossy().into_owned())
}

fn rels(paths: &[PathBuf]) -> Value {
    json!(paths.iter().map(|path| rel(path)).collect::<Vec<_>>())
}

#[test]
fn num_matches() -> TestResult {
    let vectors = vectors("banner")?;
    for case in list(&vectors, "num")? {
        let value = number(&case[0])?;
        assert_eq!(glyphs::num(value), text(&case[1])?, "{value}");
    }
    Ok(())
}

#[test]
fn weight_distance_matches() -> TestResult {
    let vectors = vectors("banner")?;
    for case in list(&vectors, "weight_distance")? {
        let file: FontFile =
            serde_json::from_value(json!({"path": "a.woff2", "weight": case["weight"]}))?;
        let target = case["target"].as_i64().ok_or("target")?;
        assert_eq!(
            banner::weight_distance(&file, target),
            case["out"].as_i64().ok_or("out")?,
            "{case}"
        );
    }
    Ok(())
}

#[test]
fn constants_match() -> TestResult {
    let vectors = vectors("banner")?;
    assert_eq!(
        fonts::DEFAULT_REQUIRED_CHARS,
        text(&vectors["default_required_chars"])?
    );
    assert_eq!(fonts::UKRAINIAN_UPPER, text(&vectors["ukrainian_upper"])?);
    Ok(())
}

#[test]
fn faces_match() -> TestResult {
    let vectors = vectors("banner-faces")?;
    for case in list(&vectors, "faces")? {
        let file = text(&case["file"])?;
        let face = Face::open(&root().join(file)).ok();
        assert_eq!(
            face.is_some(),
            case["face"].as_bool().ok_or("face")?,
            "{file}"
        );
        let Some(face) = face else { continue };
        assert_eq!(
            u64::from(face.upm()),
            case["upm"].as_u64().ok_or("upm")?,
            "{file}"
        );
        assert_eq!(
            face.cap_height().to_bits(),
            number(&case["cap_height"])?.to_bits(),
            "{file}"
        );
        let has: String = "AZaz09 .,:;!?-–—’'\"&@#%()[]ÀÉÑÜçÿ×ЇїҐґЄєІіЖжЩщЬьЮюЯя№中☃\u{301}\u{a0}"
            .chars()
            .filter(|ch| face.has(*ch))
            .collect();
        assert_eq!(has, text(&case["has"])?, "{file}");
        for row in case["missing"].as_array().ok_or("missing")? {
            assert_eq!(face.missing(text(&row[0])?), text(&row[1])?, "{file} {row}");
        }
        for row in case["widths"].as_array().ok_or("widths")? {
            let width = face.width(text(&row[0])?, number(&row[1])?)?;
            assert_eq!(width.to_bits(), number(&row[2])?.to_bits(), "{file} {row}");
        }
        for row in case["paths"].as_array().ok_or("paths")? {
            let path = face.path(
                text(&row["text"])?,
                number(&row["size"])?,
                number(&row["x"])?,
                number(&row["baseline"])?,
            )?;
            assert_eq!(path, text(&row["path"])?, "{file} {row}");
        }
    }
    Ok(())
}

#[test]
fn brand_rows_match() -> TestResult {
    let vectors = vectors("banner")?;
    for case in list(&vectors, "brand_rows")? {
        let id = text(&case["brand"])?;
        let (kit, brand) = brand_of(&vectors, id)?;
        assert_eq!(banner::text_role(&brand), case["role"].as_str(), "{id}");
        let colours = json!([
            banner::text_colour(&brand, Theme::Light),
            banner::text_colour(&brand, Theme::Dark)
        ]);
        assert_eq!(colours, case["colours"], "{id}");
        let contrast = serde_json::to_value(banner::contrast_rows(&kit, &brand))?;
        assert_eq!(contrast, case["contrast"], "{id}");
        for row in case["font_files"].as_array().ok_or("font_files")? {
            let weight = row[0].as_i64().ok_or("weight")?;
            assert_eq!(
                rels(&banner::font_files(&kit, &brand, weight)),
                row[1],
                "{id} {weight}"
            );
        }
        assert_eq!(
            banner::font_file(&kit, &brand).as_deref().and_then(rel),
            case["font_file"].as_str().map(str::to_owned),
            "{id}"
        );
        let families: Vec<Value> = brand
            .fonts
            .iter()
            .map(|(name, font)| {
                json!([
                    name,
                    font.family,
                    fonts::required_for(&brand, font),
                    fonts::is_ofl(font)
                ])
            })
            .collect();
        assert_eq!(json!(families), case["families"], "{id}");
        let (count, bytes) = fonts::embedded_size(&kit, &brand);
        assert_eq!(json!([count, bytes]), case["embedded"], "{id}");
        let files: Vec<Value> = fonts::font_files(&brand)
            .map(|(name, _, file)| json!([name, file.path]))
            .collect();
        assert_eq!(json!(files), case["files"], "{id}");
    }
    Ok(())
}

#[test]
fn banners_match() -> TestResult {
    for file in ["banner-render-a", "banner-render-b"] {
        let vectors = vectors(file)?;
        for case in list(&vectors, "banners")? {
            let id = text(&case["brand"])?;
            let marks = text(&case["marks"])?;
            let (kit, brand) = brand_of(&vectors, id)?;
            let (light, dark) = marks_of(&vectors, id, marks)?;
            let got = banner::render(&kit, &brand, light.as_deref(), dark.as_deref())?;
            let got = got.map(|banners| {
                json!({
                    "texts": banners.texts.iter().map(|(path, body)| json!([path, body])).collect::<Vec<_>>(),
                    "cards": banners.cards.iter().map(|card| json!({
                        "path": card.path, "svg": card.svg, "width": card.width, "height": card.height,
                    })).collect::<Vec<_>>(),
                })
            });
            assert_eq!(
                got.unwrap_or(Value::Null),
                case["result"],
                "{file} {id} {marks}"
            );
        }
    }
    Ok(())
}

fn marks_of(
    vectors: &Value,
    id: &str,
    which: &str,
) -> Result<(Option<String>, Option<String>), Box<dyn Error>> {
    let kit_id = text(&vectors["brands"][id]["kit"])?;
    let kit = root().join(text(&vectors["kits"][kit_id])?);
    let (light, dark) = if kit_id == "sample" {
        ("masters/mark.svg", "generated/mark-dark.svg")
    } else {
        ("logo-mark.svg", "logo-mark.svg")
    };
    let (light, dark) = (
        fs::read_to_string(kit.join(light))?,
        fs::read_to_string(kit.join(dark))?,
    );
    Ok(match which {
        "both" => (Some(light), Some(dark)),
        "light-only" => (Some(light), None),
        _ => (None, None),
    })
}

#[test]
fn lockups_match() -> TestResult {
    let vectors = vectors("banner-lockups")?;
    for case in list(&vectors, "lockups")? {
        let id = text(&case["brand"])?;
        let (kit, brand) = brand_of(&vectors, id)?;
        let svg = text(&case["svg"])?;
        assert_eq!(
            lockup::has_text(svg),
            case["has_text"].as_bool().ok_or("has_text")?,
            "{svg}"
        );
        let got = lockup::outline(&kit, &brand, svg);
        let want = &case["outline"];
        assert_eq!(got.svg, text(&want["svg"])?, "{svg}");
        assert_eq!(
            got.no_font,
            want["no_font"].as_bool().ok_or("no_font")?,
            "{svg}"
        );
        assert_eq!(got.missing, text(&want["missing"])?, "{svg}");
        assert_eq!(got.unsupported, text(&want["unsupported"])?, "{svg}");
    }
    Ok(())
}

#[test]
fn assets_match() -> TestResult {
    let vectors = vectors("banner-lockups")?;
    for case in list(&vectors, "assets")? {
        let id = text(&case["brand"])?;
        let (kit, brand) = brand_of(&vectors, id)?;
        let asset = brand
            .assets
            .iter()
            .find(|asset| asset.id == text(&case["asset"]).unwrap_or_default())
            .ok_or("asset")?;
        let rows: Vec<Value> = lockup::of_asset(&kit, &brand, asset)
            .into_iter()
            .map(|(path, out)| {
                json!([path, {"svg": out.svg, "no_font": out.no_font, "missing": out.missing, "unsupported": out.unsupported}])
            })
            .collect();
        assert_eq!(json!(rows), case["of_asset"], "{id} {}", asset.id);
        let master = fs::read_to_string(kit.join(&asset.path))?;
        assert_eq!(
            lockup::drawn(&kit, &brand, asset, &master),
            text(&case["drawn"])?,
            "{id} {}",
            asset.id
        );
    }
    Ok(())
}

#[test]
fn unescape_and_escape_match() -> TestResult {
    let vectors = vectors("banner")?;
    for case in list(&vectors, "unescape")? {
        assert_eq!(lockup::unescape(text(&case[0])?), text(&case[1])?, "{case}");
    }
    Ok(())
}

#[test]
fn font_helpers_match() -> TestResult {
    let vectors = vectors("banner")?;
    for case in list(&vectors, "ranges")? {
        let got = fonts::parse_ranges(text(&case["spec"])?);
        match case.get("ok") {
            Some(want) => {
                let pairs: Vec<Value> = got?
                    .into_iter()
                    .map(|(low, high)| json!([low, high]))
                    .collect();
                assert_eq!(json!(pairs), *want, "{case}");
            }
            None => assert!(got.is_err(), "{case}"),
        }
    }
    for case in list(&vectors, "missing_chars")? {
        let got = fonts::missing_chars(
            &root().join(text(&case["file"])?),
            text(&case["chars"])?,
            case["range"].as_str(),
        );
        match case.get("ok") {
            Some(want) => assert_eq!(json!(got?), *want, "{case}"),
            None => assert!(got.is_err(), "{case}"),
        }
    }
    for case in list(&vectors, "size_text")? {
        let count = usize::try_from(case[0].as_u64().ok_or("count")?)?;
        assert_eq!(
            fonts::size_text(count, case[1].as_u64().ok_or("size")?),
            text(&case[2])?,
            "{case}"
        );
    }
    let kit = root().join(text(&vectors["kits"]["sample"])?);
    for case in list(&vectors, "locate")? {
        let dirs: Vec<String> = case["family_dirs"]
            .as_array()
            .ok_or("dirs")?
            .iter()
            .map(|dir| text(dir).map(str::to_owned))
            .collect::<Result<_, _>>()?;
        let got = fonts::locate(&kit, text(&case["rel"])?, &dirs).and_then(|path| rel(&path));
        assert_eq!(got.as_deref(), case["out"].as_str(), "{case}");
    }
    let uri = fonts::data_uri(&kit.join("fonts/inter-semibold-subset.woff2"))?;
    assert_eq!(uri, text(&vectors["data_uri"])?);
    Ok(())
}
