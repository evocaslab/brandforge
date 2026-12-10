//! The export formats other tools read: one module per format, listed in [`crate::formats::REGISTRY`].
//!
//! Port of `src/brandforge/exporters/`; `tests/parity_export.rs` compares the files byte for byte. A renderer is a
//! pure function of the brand, and every path is kit-relative under `generated/`. The brand comes from
//! [`crate::load`], which checks the `exports:` names.

pub mod brand_yml;
pub mod design_md;
pub mod vale;

use indexmap::IndexMap;

use crate::formats::REGISTRY;
use crate::model::Brand;

/// Kit-relative path to text.
pub type Files = IndexMap<&'static str, String>;

/// `generated/tokens.json` (DTCG), written on every build.
#[must_use]
pub fn dtcg(brand: &Brand) -> Files {
    Files::from([("generated/tokens.json", crate::tokens::tokens_json(brand))])
}

/// The files of the always-on exporters and of those `exports:` names, in registry order.
#[must_use]
pub fn render_selected(brand: &Brand) -> Files {
    REGISTRY
        .iter()
        .filter(|format| format.always_on || brand.exports.iter().any(|name| name == format.name))
        .flat_map(|format| (format.render)(brand))
        .collect()
}
