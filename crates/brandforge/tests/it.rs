//! One test binary for the whole crate: the library is linked once instead of once per file, and the tests of
//! all files run in parallel. `Cargo.toml` sets `autotests = false`, so a new file needs its `mod` line here
//! (`every_test_file_is_listed` fails without it). One file: `cargo test --test it cli_misc::`.

mod acceptance;
mod agy_findings;
mod book;
mod cli;
mod cli_misc;
mod dark_block;
mod desk_bugs;
mod dev_sketch;
mod explorations;
mod export_vale_dtcg;
mod export_validators;
mod from_image;
mod icon_source;
mod identity;
mod kit_modes;
mod legal;
mod light_kit;
mod long_form;
mod mark_contrast;
mod org_profile;
mod parity;
mod parity_animation;
mod parity_banner;
mod parity_book;
mod parity_book_page;
mod parity_book_render;
mod parity_build;
mod parity_check;
mod parity_colour;
mod parity_dev;
mod parity_export;
mod parity_loader;
mod parity_report;
mod parity_scaffold;
mod parity_svgtools;
mod parity_tokens;
mod readme_logo;
mod recorded;
mod release_gate;
mod review_bugs;
mod safety;
mod self_contained;
#[path = "../src/temp_folder.rs"]
mod temp_folder;
mod values;

#[test]
fn every_test_file_is_listed() -> std::io::Result<()> {
    let listed = include_str!("it.rs");
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|extension| extension == "rs") {
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            assert!(
                stem == "it" || listed.contains(&format!("\nmod {stem};\n")),
                "tests/{stem}.rs is not listed in tests/it.rs, so it never runs"
            );
        }
    }
    Ok(())
}
