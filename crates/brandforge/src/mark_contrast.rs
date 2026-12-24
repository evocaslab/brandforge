//! The house rule `mark-contrast`: the mark and the favicon are visible on the kit's light and dark paper.
//!
//! WCAG exempts logos from its contrast minimums, so this is our own rule, with two limits of our own. It reuses the
//! toolbar calculation on the drawing's best colour: under [`INVISIBLE`] it is practically invisible (an error: a
//! mark at 1.02:1 on white once passed), under 3:1 it is hard to see (a warning: good-looking marks measured 2.47:1
//! and 2.49:1). Only what is really painted counts ([`painted`]); a drawing whose colours are not all known is a note,
//! never an error, and an unreadable one is left to the master checks.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use regex::{Captures, Regex};

use crate::assets::favicon_source;
use crate::build::{self, dark_mapping};
use crate::check::Severity;
use crate::colour::{Rgb, threshold};
use crate::extension::best_colour;
use crate::lockup;
use crate::model::{Asset, Brand, Form, PairKind, PairLevel};
use crate::painted::{self, Painted};
use crate::svgtools::{Piece, normalise_hex, recolour, scheme_pieces};

/// The house limit under which a drawing is practically invisible on its paper.
const INVISIBLE: f64 = 1.5;

static ATTRIBUTE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r#"\b(fill|stroke)=(["'])(#[0-9A-Fa-f]{3}(?:[0-9A-Fa-f]{3})?)(["'])"#).ok()
});

/// One finding: a drawing that no colour makes stand out on one paper, or one that cannot be judged.
#[derive(Debug)]
pub struct Faint {
    /// An error under [`INVISIBLE`], a warning under 3:1, a note when not judged.
    pub severity: Severity,
    /// The master's path, relative to the kit.
    pub path: String,
    /// What is wrong, ready to print.
    pub message: String,
}

/// The SVG a drawing is on the light and on the dark paper.
struct Shown {
    light: String,
    dark: String,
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
        for (theme, hex, svg) in [
            ("light", &paper.light, &shown.light),
            ("dark", &paper.dark, &shown.dark),
        ] {
            let Some(background) = Rgb::parse(hex) else {
                continue;
            };
            let colours = match painted::colours(svg) {
                Ok(colours) => over(&colours, background),
                Err(reason) => {
                    if let Some(reason) = reason {
                        let message = format!("{name}: not judged, {reason} ({})", asset.path);
                        if found.iter().all(|f: &Faint| f.message != message) {
                            found.push(Faint {
                                severity: Severity::Note,
                                path: asset.path.clone(),
                                message,
                            });
                        }
                    }
                    continue;
                }
            };
            let Some((colour, value)) = best_colour(&colours, background) else {
                continue;
            };
            if value < required {
                let (severity, verdict) = if value < INVISIBLE {
                    (
                        Severity::Error,
                        format!("under {INVISIBLE}:1, practically invisible"),
                    )
                } else {
                    (
                        Severity::Warning,
                        format!("under {required}:1, hard to see"),
                    )
                };
                found.push(Faint {
                    severity,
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

/// What `asset` looks like on each paper. `generated` is the `favicon.svg` cut from it, whose dark style swaps only
/// the colours painted by a `fill` or `stroke` attribute.
fn shown(kit: &Path, brand: &Brand, asset: &Asset, generated: bool) -> Option<Shown> {
    let text = fs::read_to_string(kit.join(&asset.path)).ok()?;
    let master = recolour(&lockup::drawn(kit, brand, asset, &text), &BTreeMap::new());
    let dark = if generated {
        swap_attributes(&master, &dark_mapping(brand, Some(asset)))
    } else if asset.dark {
        build::dark_version(kit, brand, asset, &master).ok()?
    } else {
        master.clone()
    };
    Some(Shown {
        light: under_scheme(&master, false),
        dark: under_scheme(&dark, true),
    })
}

/// The SVG as one colour scheme applies it: its own blocks unwrapped in place, the other scheme's dropped. A later
/// rule for the same class then replaces the earlier one, as in a browser.
fn under_scheme(svg: &str, dark: bool) -> String {
    scheme_pieces(svg)
        .into_iter()
        .map(|piece| match piece {
            Piece::Plain(plain) => plain,
            Piece::Block {
                dark: block, body, ..
            } if block == dark => body,
            Piece::Block { .. } => "",
        })
        .collect()
}

fn swap_attributes(svg: &str, mapping: &BTreeMap<String, String>) -> String {
    ATTRIBUTE.as_ref().map_or_else(
        || svg.to_owned(),
        |attribute| {
            attribute
                .replace_all(svg, |found: &Captures<'_>| {
                    let colour = mapping
                        .get(&normalise_hex(&found[3]))
                        .map_or(&found[3], String::as_str);
                    format!("{}={}{colour}{}", &found[1], &found[2], &found[4])
                })
                .into_owned()
        },
    )
}

/// The hex colours seen when `colours` are laid over `background`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a blend of two channels stays within 0 to 255"
)]
fn over(colours: &[Painted], background: Rgb) -> BTreeSet<String> {
    colours
        .iter()
        .map(|painted| {
            let [r, g, b] = std::array::from_fn(|at| {
                let (top, under) = (f64::from(painted.rgb[at]), f64::from(background.0[at]));
                (top - under).mul_add(painted.alpha, under).round() as u8
            });
            format!("#{r:02X}{g:02X}{b:02X}")
        })
        .collect()
}
