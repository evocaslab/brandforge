//! brandforge: the typed `brand.yaml` model, its loader and the generated JSON Schema, plus the parts of the tool
//! already ported from the Python reference (colour rules, the asset resolver, the command line).

pub mod assets;
pub mod bootstrap;
pub mod cli;
pub mod colour;
pub mod fonts;
pub mod formats;
mod grouped;
mod inherit;
pub mod load;
pub mod migrate;
pub mod model;
mod rules;
pub mod scaffold;
mod text;
pub mod tokens;
