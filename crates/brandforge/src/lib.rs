//! brandforge: the typed `brand.yaml` model, its loader and the generated JSON Schema, plus the parts of the tool
//! already ported from the Python reference (colour rules, the asset resolver, the command line).

pub mod animation;
pub mod assets;
pub mod banner;
pub mod booktext;
pub mod bootstrap;
pub mod build;
pub mod check;
pub mod cli;
pub mod colour;
pub mod exporters;
pub mod extension;
pub mod fonts;
pub mod formats;
pub mod glyphs;
mod grouped;
mod inherit;
pub mod legal;
pub mod load;
pub mod lockup;
pub mod migrate;
pub mod model;
pub mod preview;
pub mod preview_text;
pub mod pyyaml;
pub mod raster;
mod rules;
pub mod scaffold;
pub mod sheet;
pub mod still;
pub mod svgtools;
pub mod terminal;
mod text;
pub mod timeline;
pub mod tokens;
