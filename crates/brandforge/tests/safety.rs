//! Safety paths: a document that nests too deep is refused, and a write that leaves the kit unloadable is undone.

#![allow(clippy::unwrap_used, reason = "test file")]

use crate::temp_folder::TempFolder;
use std::fs;
use std::thread;

use brandforge::family::{Change, apply_update};
use brandforge::load::load_brand;
use brandforge::svgtools::{SvgError, parse};
use brandforge::upgrade;

const LIGHT: &str = "schema: 1\nprofile: cli\nname: example-lint\ntagline: Finds mistakes in example files.\n\
                     mark: {colour: \"#0B7285\"}\n";

/// A schema this build does not know, so the kit does not load.
const BROKEN: &str = "schema: 99\n";

fn light_kit(name: &str) -> TempFolder {
    let kit = TempFolder::new(&format!("safety-{name}")).unwrap();
    fs::write(kit.join("brand.yaml"), LIGHT).unwrap();
    load_brand(&kit).unwrap();
    kit
}

fn nested(groups: usize) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\">{}{}</svg>",
        "<g>".repeat(groups),
        "</g>".repeat(groups)
    )
}

/// The walk is recursive and the tool parses on its main thread, so the test takes a main thread's 8 MiB, not the
/// 2 MiB of a test thread.
#[test]
fn a_document_that_nests_too_deep_is_refused() {
    let parsed = thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| [500, 1001].map(|groups| parse(&nested(groups)).map(|_| ())))
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(parsed, [Ok(()), Err(SvgError::TooDeep)]);
}

#[test]
fn a_family_update_that_breaks_the_kit_is_undone() {
    let kit = light_kit("family");
    let (old, new) = (kit.join("brand.yaml"), kit.join("family/added.svg"));
    let changes = [(&old, BROKEN), (&new, "<svg/>")].map(|(path, text)| Change {
        path: path.clone(),
        new: text.as_bytes().to_vec(),
        diff: "changed".to_owned(),
    });

    assert!(apply_update(&kit, &changes).is_err());
    assert_eq!(fs::read_to_string(&old).unwrap(), LIGHT);
    assert!(!new.exists(), "the new file stayed");
}

#[test]
fn an_upgrade_that_breaks_the_kit_is_undone() {
    let kit = light_kit("upgrade");
    let mut plan = upgrade::plan(&kit).unwrap();
    assert_ne!(
        plan.files,
        [] as [(std::path::PathBuf, std::vec::Vec<u8>); 0]
    );
    assert!(plan.files.iter().all(|(path, _)| !path.exists()));
    BROKEN.clone_into(&mut plan.new);

    assert!(upgrade::apply(&kit, &plan).is_err());
    assert_eq!(fs::read_to_string(&plan.brand_file).unwrap(), LIGHT);
    for (path, _) in &plan.files {
        assert!(!path.exists(), "{} stayed", path.display());
    }
}
