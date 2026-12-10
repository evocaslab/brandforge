//! Self-hosted brand fonts: the `@font-face` rules.
//!
//! Port of the rule half of `src/brandforge/fonts.py`; file lookup and glyph coverage come with `check` and `build`.
//! Font paths in brand.yaml are relative to the kit, and `tokens.css` lives in `<kit>/generated/`.

use crate::model::{Brand, Font, FontFile, FontStyle, Weight};

fn css_string(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Url of the file seen from `<kit>/generated/`.
#[must_use]
pub fn face_url(file: &FontFile) -> String {
    format!("../{}", file.path.replace('\\', "/"))
}

/// The `@font-face` rule of one file, loaded from `src`.
#[must_use]
pub fn font_face(font: &Font, file: &FontFile, src: &str) -> String {
    let style = match file.style {
        FontStyle::Normal => "normal",
        FontStyle::Italic => "italic",
    };
    let weight = match &file.weight {
        Weight::Number(number) => number.to_string(),
        Weight::Text(text) => text.clone(),
    };
    let range = file
        .unicode_range
        .as_ref()
        .map(|range| format!("  unicode-range: {range};\n"))
        .unwrap_or_default();
    format!(
        "@font-face {{\n  font-family: {};\n  font-style: {style};\n  font-weight: {weight};\n  \
         font-display: swap;\n  src: url({}) format(\"woff2\");\n{range}}}",
        css_string(&font.family),
        css_string(src),
    )
}

/// One rule per declared file; `src_of` returns its url, or `None` to skip the file.
#[must_use]
pub fn font_faces(brand: &Brand, src_of: impl Fn(&FontFile) -> Option<String>) -> Vec<String> {
    brand
        .fonts
        .values()
        .flat_map(|font| font.files.iter().map(move |file| (font, file)))
        .filter_map(|(font, file)| src_of(file).map(|src| font_face(font, file, &src)))
        .collect()
}
