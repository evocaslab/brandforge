//! The house rule `mark-contrast`: the mark and the favicon are visible on the kit's light and dark paper.
//!
//! WCAG exempts logos from its contrast minimums, so this is our own rule, with two limits of our own. It reuses the
//! toolbar calculation on the drawing's best colour: under [`INVISIBLE`] it is practically invisible (an error: a
//! mark at 1.02:1 on white once passed), under 3:1 it is hard to see (a warning: good-looking marks measured 2.47:1
//! and 2.49:1). A master with no hex colour (`currentColor`, the implicit black) is not judged, and an unreadable one
//! is left to the master checks.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::assets::favicon_source;
use crate::build::{self, dark_mapping};
use crate::colour::{Rgb, threshold};
use crate::extension::best_colour;
use crate::lockup;
use crate::model::{Asset, Brand, Form, PairKind, PairLevel};
use crate::svgtools::{Piece, normalise_hex, recolour, scheme_pieces, used_colours};

/// The house limit under which a drawing is practically invisible on its paper.
const INVISIBLE: f64 = 1.5;

/// One drawing that no colour makes stand out on one paper.
#[derive(Debug)]
pub struct Faint {
    /// Under [`INVISIBLE`]: an error rather than a warning.
    pub invisible: bool,
    /// The master's path, relative to the kit.
    pub path: String,
    /// What is wrong, ready to print.
    pub message: String,
}

/// The colours a drawing shows on the light and on the dark paper.
struct Shown {
    light: BTreeSet<String>,
    dark: BTreeSet<String>,
}

/// The mark and the favicon that fail on a paper; `None` when the kit has no `paper` role to judge them on.
#[must_use]
pub fn faint(kit: &Path, brand: &Brand) -> Option<Vec<Faint>> {
    let mark = brand.assets.iter().find(|asset| asset.form == Form::Mark);
    let own_favicon = brand
        .assets
        .iter()
        .find(|asset| asset.form == Form::Favicon);
    // Without a favicon master of its own, `build` cuts `favicon.svg` from this one.
    let source = own_favicon
        .is_none()
        .then(|| favicon_source(brand))
        .flatten()
        .and_then(|id| brand.assets.iter().find(|asset| asset.id == id));
    if mark.is_none() && own_favicon.is_none() {
        return Some(Vec::new());
    }
    let paper = brand.roles.get("paper")?;
    let drawings = [
        ("mark", mark, false),
        ("favicon", own_favicon, false),
        ("favicon", source, true),
    ];
    let required = threshold(PairKind::Ui, PairLevel::Aa);
    let mut found = Vec::new();
    for (name, asset, generated) in drawings {
        let Some(asset) = asset else { continue };
        let Some(shown) = shown(kit, brand, asset, generated) else {
            continue;
        };
        for (theme, hex, colours) in [
            ("light", &paper.light, &shown.light),
            ("dark", &paper.dark, &shown.dark),
        ] {
            let Some(background) = Rgb::parse(hex) else {
                continue;
            };
            let Some((colour, value)) = best_colour(colours, background) else {
                continue;
            };
            if value < required {
                let invisible = value < INVISIBLE;
                let verdict = if invisible {
                    format!("under {INVISIBLE}:1, practically invisible")
                } else {
                    format!("under {required}:1, hard to see")
                };
                found.push(Faint {
                    invisible,
                    path: asset.path.clone(),
                    message: format!(
                        "{name} on the {theme} paper {}: its best colour {} is {value:.2}:1, {verdict} \
                         (house rule, WCAG exempts logos: change the colours of {} or the `paper` role)",
                        hex.to_uppercase(),
                        colour.to_uppercase(),
                        asset.path,
                    ),
                });
            }
        }
    }
    Some(found)
}

/// The colours of `asset` on each paper. `generated` is the `favicon.svg` cut from it, whose dark style swaps only
/// the colours painted by a `fill` or `stroke` attribute.
fn shown(kit: &Path, brand: &Brand, asset: &Asset, generated: bool) -> Option<Shown> {
    let text = fs::read_to_string(kit.join(&asset.path)).ok()?;
    let master = recolour(&lockup::drawn(kit, brand, asset, &text), &BTreeMap::new());
    let (mut base, mut own_dark) = (String::new(), String::new());
    for piece in scheme_pieces(&master) {
        match piece {
            Piece::Plain(plain) => base.push_str(plain),
            Piece::Block {
                dark: true, body, ..
            } => own_dark.push_str(body),
            Piece::Block { body, .. } => base.push_str(body),
        }
    }
    let light = used_colours(&base);
    let mut dark = if generated {
        let mapping = dark_mapping(brand, Some(asset));
        light
            .iter()
            .map(|colour| {
                let painted = ["fill", "stroke"].iter().any(|prop| {
                    master.contains(&format!("{prop}=\"{colour}\""))
                        || master.contains(&format!("{prop}='{colour}'"))
                });
                mapping
                    .get(&normalise_hex(colour))
                    .filter(|_| painted)
                    .unwrap_or(colour)
                    .clone()
            })
            .collect()
    } else if asset.dark {
        used_colours(&build::dark_version(kit, brand, asset, &master).ok()?)
    } else {
        light.clone()
    };
    dark.extend(used_colours(&own_dark));
    Some(Shown { light, dark })
}
