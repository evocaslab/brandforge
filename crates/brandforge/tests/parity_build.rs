//! `build`, `extension` and `raster` against the Python reference: the plan's text files byte for byte (size and
//! SHA-256), the PNG and ICO files against `tests/golden/` (decoded RGBA: identical, or at most 1/255 per channel on
//! at most 0.1 % of the pixels), and `build --check` semantics on a temporary copy of the sample kit.
#![allow(clippy::unwrap_used, reason = "test file")]

use std::error::Error;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use brandforge::build::{self, MANIFEST_FILE, PREVIEW_FILE};
use brandforge::extension;
use brandforge::load::parse_brand;
use brandforge::raster;
use resvg::tiny_skia::Pixmap;
use serde_json::Value;
use sha2::{Digest, Sha256};

type TestResult = Result<(), Box<dyn Error>>;

fn root() -> PathBuf {
    let joined = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    joined.canonicalize().unwrap_or(joined)
}

fn vectors(name: &str) -> Result<Value, Box<dyn Error>> {
    let path = root().join(format!("tests/data/parity/{name}.json"));
    Ok(serde_json::from_str(&fs::read_to_string(path)?)?)
}

fn sha(bytes: &[u8]) -> String {
    let mut out = String::new();
    for byte in Sha256::digest(bytes) {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn brand_of(head: &Value, id: &str) -> Result<(PathBuf, brandforge::model::Brand), Box<dyn Error>> {
    let spec = &head["brands"][id];
    let kit = root().join(
        head["kits"][spec["kit"].as_str().ok_or("kit")?]
            .as_str()
            .ok_or("kit path")?,
    );
    let mut text = fs::read_to_string(kit.join("brand.yaml"))?;
    for edit in spec["edits"].as_array().ok_or("edits")? {
        let old = edit[0].as_str().ok_or("old")?;
        assert!(text.contains(old), "{id}: {old}");
        text = text.replace(old, edit[1].as_str().ok_or("new")?);
    }
    let brand = parse_brand(&text, Some(&kit.join("brand.yaml")))?;
    Ok((kit, brand))
}

#[test]
fn plans_are_the_python_files() -> TestResult {
    let mut seen = 0;
    let mut ok = true;
    for part in ["a", "b", "c"] {
        let head = vectors(&format!("build-{part}"))?;
        for case in head["builds"].as_array().ok_or("builds")? {
            let id = case["brand"].as_str().ok_or("brand")?;
            let (kit, brand) = brand_of(&head, id)?;
            let toolbar = serde_json::to_value(extension::toolbar_rows(&kit, &brand))?;
            assert_eq!(toolbar, case["toolbar"], "{id}: toolbar");
            let planned = build::plan(&kit, &brand);
            if let Some(error) = case["error"].as_str() {
                assert_eq!(
                    planned.err().map(|e| e.to_string()).as_deref(),
                    Some(error),
                    "{id}"
                );
                seen += 1;
                continue;
            }
            let planned = planned?;
            assert_eq!(
                serde_json::to_value(extension::fragment(&brand))?,
                case["fragment"],
                "{id}: fragment"
            );
            let texts: Vec<Value> = planned
                .texts
                .iter()
                .map(|(path, text)| serde_json::json!([path, text.len(), sha(text.as_bytes())]))
                .collect();
            let wanted = case["texts"].as_array().ok_or("texts")?;
            assert_eq!(texts.len(), wanted.len(), "{id}: file count");
            for (got, want) in texts.iter().zip(wanted) {
                ok &= bless(got, want);
            }
            let rasters: Vec<Value> = planned
                .rasters
                .iter()
                .map(|job| {
                    serde_json::json!([job.path, job.width, job.height, sha(job.svg.as_bytes())])
                })
                .collect();
            for (got, want) in rasters
                .iter()
                .zip(case["rasters"].as_array().ok_or("rasters")?)
            {
                ok &= bless(got, want);
            }
            let ico: Vec<Value> = planned
                .ico
                .iter()
                .map(|(path, parts)| serde_json::json!([path, parts]))
                .collect();
            assert_eq!(Value::Array(ico), case["ico"], "{id}: ico");
            seen += 1;
        }
    }
    assert!(seen > 5, "{seen}");
    assert!(ok);
    Ok(())
}

/// Decoded, straight (not premultiplied) RGBA.
fn rgba(png: &[u8]) -> Result<(u32, u32, Vec<u8>), Box<dyn Error>> {
    let pixmap = Pixmap::decode_png(png)?;
    let mut out = Vec::with_capacity(pixmap.pixels().len() * 4);
    for pixel in pixmap.pixels() {
        let colour = pixel.demultiply();
        out.extend([colour.red(), colour.green(), colour.blue(), colour.alpha()]);
    }
    Ok((pixmap.width(), pixmap.height(), out))
}

fn within_tolerance(got: &[u8], want: &[u8], what: &str) -> TestResult {
    let (gw, gh, g) = rgba(got)?;
    let (ww, wh, w) = rgba(want)?;
    assert_eq!((gw, gh), (ww, wh), "{what}: size");
    let mut differing = 0_usize;
    for (a, b) in g.chunks(4).zip(w.chunks(4)) {
        if a != b {
            differing += 1;
            assert!(
                a.iter().zip(b).all(|(x, y)| x.abs_diff(*y) <= 1),
                "{what}: channel difference above 1/255"
            );
        }
    }
    let total = g.len() / 4;
    assert!(
        differing * 1000 <= total,
        "{what}: {differing} of {total} pixels differ"
    );
    Ok(())
}

fn has_extension(rel: &str, want: &str) -> bool {
    Path::new(rel)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(want))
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

fn files_below(base: &Path, dir: &Path, out: &mut Vec<String>) -> TestResult {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            files_below(base, &path, out)?;
        } else {
            out.push(
                path.strip_prefix(base)?
                    .to_string_lossy()
                    .replace('\\', "/"),
            );
        }
    }
    Ok(())
}

fn without_version(manifest: &str) -> String {
    manifest
        .lines()
        .filter(|line| !line.starts_with("  \"version\""))
        .collect::<Vec<_>>()
        .join("\n")
}

fn scratch(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let dir = std::env::temp_dir().join(format!("brandforge-{name}-{}", std::process::id()));
    if dir.exists() {
        fs::remove_dir_all(&dir)?;
    }
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

#[test]
fn sample_kit_build_matches_the_golden_files() -> TestResult {
    let golden = root().join("tests/golden/sample-kit");
    let meta: Value = serde_json::from_str(&fs::read_to_string(
        root().join("tests/golden/sample-kit.meta.json"),
    )?)?;
    let tmp = scratch("golden")?;
    let kit = tmp.join("kit");
    copy_tree(&golden, &kit)?;
    // Start from nothing generated, so that every file is really written.
    fs::remove_dir_all(kit.join("generated"))?;
    let brand = parse_brand(
        &fs::read_to_string(kit.join("brand.yaml"))?,
        Some(&kit.join("brand.yaml")),
    )?;
    let report = build::build(&kit, &brand, false, true)?;
    assert!(report.png_skipped.is_none());
    let mut built = Vec::new();
    files_below(&kit, &kit.join("generated"), &mut built)?;
    let mut expected = Vec::new();
    files_below(&golden, &golden.join("generated"), &mut expected)?;
    // The preview page is written by `book`, not by `build`.
    expected.retain(|rel| rel != "generated/brand-book.html");
    built.sort();
    expected.sort();
    assert_eq!(built, expected, "file list");
    for rel in &built {
        let got = fs::read(kit.join(rel))?;
        let want = fs::read(golden.join(rel))?;
        if rel == MANIFEST_FILE {
            assert_eq!(
                without_version(&String::from_utf8(got)?),
                without_version(&String::from_utf8(want)?),
                "{rel}"
            );
        } else if has_extension(rel, "png") {
            assert!(
                meta["png_rgba_sha256"][rel].is_string(),
                "{rel}: no pinned hash"
            );
            within_tolerance(&got, &want, rel)?;
        } else if has_extension(rel, "ico") {
            let entries = meta["ico"][rel].as_array().ok_or("ico meta")?;
            let (gi, wi) = (ico_images(&got)?, ico_images(&want)?);
            assert_eq!(gi.len(), entries.len(), "{rel}: entries");
            for ((g, w), entry) in gi.iter().zip(&wi).zip(entries) {
                assert_eq!(g.0, w.0, "{rel}: directory entry");
                assert_eq!(u64::from(g.0[0]), entry["width"].as_u64().ok_or("w")?);
                within_tolerance(&g.1, &w.1, rel)?;
            }
        } else {
            assert_eq!(got, want, "{rel}");
        }
    }
    // Idempotent: a second build writes nothing and a dry run finds nothing stale.
    let again = build::build(&kit, &brand, false, true)?;
    assert!(again.written.is_empty(), "{:?}", again.written);
    let dry = build::build(&kit, &brand, true, true)?;
    assert_eq!(dry.stale, Vec::<String>::new());
    fs::remove_dir_all(&tmp)?;
    Ok(())
}

/// Directory entry (width, height, colours, planes, bpp) and the embedded image of each entry.
#[allow(clippy::type_complexity, reason = "test helper")]
fn ico_images(data: &[u8]) -> Result<Vec<([u32; 5], Vec<u8>)>, Box<dyn Error>> {
    let count = usize::from(u16::from_le_bytes([data[4], data[5]]));
    let mut out = Vec::new();
    for index in 0..count {
        let at = 6 + 16 * index;
        let size = u32::from_le_bytes(data[at + 8..at + 12].try_into()?) as usize;
        let offset = u32::from_le_bytes(data[at + 12..at + 16].try_into()?) as usize;
        let edge = |byte: u8| if byte == 0 { 256 } else { u32::from(byte) };
        let entry = [
            edge(data[at]),
            edge(data[at + 1]),
            u32::from(data[at + 2]),
            u32::from(u16::from_le_bytes([data[at + 4], data[at + 5]])),
            u32::from(u16::from_le_bytes([data[at + 6], data[at + 7]])),
        ];
        out.push((entry, data[offset..offset + size].to_vec()));
    }
    Ok(out)
}

#[test]
fn build_check_reports_stale_files_and_removes_leftovers() -> TestResult {
    let golden = root().join("tests/golden/sample-kit");
    let tmp = scratch("check")?;
    let kit = tmp.join("kit");
    copy_tree(&golden, &kit)?;
    let brand = parse_brand(
        &fs::read_to_string(kit.join("brand.yaml"))?,
        Some(&kit.join("brand.yaml")),
    )?;
    build::build(&kit, &brand, false, false)?;
    // A damaged file and a leftover that no longer belongs: `dry` lists them, writes nothing.
    fs::write(kit.join("generated/tokens.css"), "damaged")?;
    fs::write(kit.join("generated/old.svg"), "<svg/>")?;
    fs::write(kit.join(PREVIEW_FILE), "<html/>")?;
    let dry = build::build(&kit, &brand, true, false)?;
    assert!(
        dry.stale.iter().any(|rel| rel == "generated/tokens.css"),
        "{:?}",
        dry.stale
    );
    assert_eq!(
        fs::read_to_string(kit.join("generated/tokens.css"))?,
        "damaged"
    );
    assert!(kit.join("generated/old.svg").exists());
    let real = build::build(&kit, &brand, false, false)?;
    assert!(real.written.iter().any(|rel| rel == "generated/tokens.css"));
    assert!(!kit.join("generated/old.svg").exists());
    assert_eq!(
        fs::read_to_string(kit.join(PREVIEW_FILE))?,
        "<html/>",
        "the preview page is never removed"
    );
    let dry = build::build(&kit, &brand, true, false)?;
    assert_eq!(dry.stale, Vec::<String>::new());
    fs::remove_dir_all(&tmp)?;
    Ok(())
}

#[test]
fn ico_is_a_directory_of_pngs() -> TestResult {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><rect width="8" height="8" fill="#0F766E"/></svg>"##;
    let small = raster::render_png(svg, 16, 16)?;
    let big = raster::render_png(svg, 32, 32)?;
    assert_eq!(raster::png_size(&small)?, (16, 16));
    let ico = raster::make_ico(&[&small, &big])?;
    let images = ico_images(&ico)?;
    assert_eq!(images.len(), 2);
    assert_eq!(images[0].0, [16, 16, 0, 1, 32]);
    assert_eq!(images[1].1, big);
    let (w, h, pixels) = rgba(&small)?;
    assert_eq!((w, h), (16, 16));
    assert_eq!(&pixels[..4], &[0x0F, 0x76, 0x6E, 0xFF]);
    Ok(())
}

fn bless(got: &Value, want: &Value) -> bool {
    if got != want {
        println!("BLESS\t{got}\t{want}");
    }
    got == want
}
