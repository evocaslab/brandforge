//! The export formats `brandforge formats` lists: the metadata of `src/brandforge/exporters/` and the renderer of
//! each. `tests/cli.rs` compares the list with the Python reference's.

use serde::Serialize;

use crate::exporters::{self, Files};
use crate::model::Brand;

#[derive(Debug, Serialize)]
pub struct Format {
    /// What `exports:` lists.
    pub name: &'static str,
    pub spec: &'static str,
    pub spec_version: &'static str,
    pub url: &'static str,
    /// Written on every build; otherwise only when `exports:` names it.
    pub always_on: bool,
    /// Every kit-relative path the exporter may write.
    pub outputs: &'static [&'static str],
    pub note: &'static str,
    #[serde(skip)]
    pub render: fn(&Brand) -> Files,
}

pub const REGISTRY: [Format; 4] = [
    Format {
        name: "dtcg",
        render: exporters::dtcg,
        spec: "W3C Design Tokens Format Module (DTCG)",
        spec_version: "2025.10",
        url: "https://www.designtokens.org/tr/2025.10/format/",
        always_on: true,
        outputs: &["generated/tokens.json"],
        note: "Colour roles (light and dark), font families, self-hosted fonts and typed custom tokens.",
    },
    Format {
        name: "brand-yml",
        render: exporters::brand_yml::render,
        spec: "brand.yml (Posit)",
        spec_version: "Quarto 1.6.37 schema",
        url: "https://posit-dev.github.io/brand-yml/",
        always_on: false,
        outputs: &["generated/_brand.yml"],
        note: "Quarto and Shiny brand file: name, logos (light and dark), colour palette and theme, \
               self-hosted fonts.",
    },
    Format {
        name: "vale",
        render: exporters::vale::render,
        spec: "Vale styles and vocabularies",
        spec_version: "3",
        url: "https://vale.sh/docs/styles",
        always_on: false,
        outputs: &[
            "generated/vale/Brand/Banned.yml",
            "generated/vale/Brand/BannedWords.yml",
            "generated/vale/config/vocabularies/Brand/accept.txt",
        ],
        note: "voice: banned words as error rules (substitution or existence) and the spellings as an accept \
               vocabulary.",
    },
    Format {
        name: "design-md",
        render: exporters::design_md::render,
        spec: "DESIGN.md (Google Labs)",
        spec_version: "alpha",
        url: "https://github.com/google-labs-code/design.md/blob/main/docs/spec.md",
        always_on: false,
        outputs: &["generated/DESIGN.md"],
        note: "Design system file for coding agents: colour, typography and motion tokens, plus voice and do's \
               and don'ts.",
    },
];
