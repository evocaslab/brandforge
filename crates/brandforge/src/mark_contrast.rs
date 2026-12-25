//! The house rule `mark-contrast`: the mark and the favicon are visible on the kit's light and dark paper.
//!
//! WCAG exempts logos from its contrast minimums, so this is our own rule, with two limits of our own. It reuses the
//! toolbar calculation on the drawing's best colour: under [`INVISIBLE`] it is practically invisible (an error: a
//! mark at 1.02:1 on white once passed), under 3:1 it is hard to see (a warning: good-looking marks measured 2.47:1
//! and 2.49:1). Only what is really painted counts ([`painted`]); a drawing that shows nothing is an error, with or
//! without a `paper` role; one whose colours are not all known is a note, never an error, and an unreadable one is left
//! to the master checks.

use std::collections::{BTreeMap, BTreeSet};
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
use crate::painted::{self, Painted, Unjudged};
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

/// What the rule found.
#[derive(Debug, Default)]
pub struct Judged {
    /// The kit has no `paper` role, so only blank drawings are reported.
    pub no_paper: bool,
    /// One entry per drawing and message.
    pub found: Vec<Faint>,
}

impl Judged {
    /// Record a finding once: both themes of a drawing often say the same.
    fn add(&mut self, severity: Severity, path: &str, message: String) {
        if self.found.iter().all(|f| f.message != message) {
            self.found.push(Faint {
                severity,
                path: path.to_owned(),
                message,
            });
        }
    }
}

/// The mark and the favicon that are blank, or that fail on a paper.
#[must_use]
pub fn faint(kit: &Path, brand: &Brand) -> Judged {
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
    let mut judged = Judged::default();
    if mark.is_none() && own_favicon.is_none() && source.is_none() {
        return judged;
    }
    let paper = brand.roles.get("paper");
    judged.no_paper = paper.is_none();
    let drawings = [
        ("mark", mark, false),
        ("favicon", own_favicon, false),
        ("favicon", source, true),
    ];
    let required = threshold(PairKind::Ui, PairLevel::Aa);
    for (name, asset, generated) in drawings {
        let Some(asset) = asset else { continue };
        let Some(shown) = shown(kit, brand, asset, generated) else {
            continue;
        };
        for (theme, hex, svg) in [
            ("light", paper.map(|role| &role.light), &shown.light),
            ("dark", paper.map(|role| &role.dark), &shown.dark),
        ] {
            let colours = match painted::colours(svg) {
                Ok(colours) => colours,
                Err(Unjudged::Blank) => {
                    let message = format!(
                        "{name}: it is blank, nothing visible is drawn at a small size ({})",
                        asset.path
                    );
                    judged.add(Severity::Error, &asset.path, message);
                    continue;
                }
                Err(Unjudged::Unknown(reason)) => {
                    let message = format!("{name}: not judged, {reason} ({})", asset.path);
                    judged.add(Severity::Note, &asset.path, message);
                    continue;
                }
                Err(Unjudged::Unreadable) => continue,
            };
            let Some(hex) = hex else { continue };
            let Some(background) = Rgb::parse(hex) else {
                continue;
            };
            let colours = over(&colours, background);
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
                let message = format!(
                    "{name} on the {theme} paper {}: its best colour {} is {value:.2}:1, {verdict} \
                     (house rule, WCAG exempts logos: change the colours of {} or the `paper` role)",
                    hex.to_uppercase(),
                    colour.to_uppercase(),
                    asset.path,
                );
                judged.add(severity, &asset.path, message);
            }
        }
    }
    judged
}

/// What `asset` looks like on each paper. `generated` is the `favicon.svg` cut from it, whose dark style swaps only
/// the colours painted by a `fill` or `stroke` attribute.
fn shown(kit: &Path, brand: &Brand, asset: &Asset, generated: bool) -> Option<Shown> {
    let text = build::asset_text(kit, brand, asset).ok()?;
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
