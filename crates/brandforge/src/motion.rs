//! `mark.motion:`: an animated copy of a generated mark, for `mark-animated.svg` and the README banner. It plays once;
//! the still drawing is what a reader sees without animation or with reduced motion (the rules of [`crate::animation`]).
//! The favicon and the mark itself stay still.

use serde::Deserialize;
use serde_json::json;

use crate::animation;
use crate::model::{Animation, Profile};

/// How a generated mark comes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Motion {
    /// The outlines of the tile and the letters draw, then fill.
    Draw,
    /// The letters turn into place.
    Settle,
    /// The letters grow once and come back.
    Pulse,
    #[serde(rename = "none")]
    Still,
}

impl Motion {
    /// What a kit gets that does not say: a command-line tool draws its mark, anything else stays still.
    #[must_use]
    pub const fn default_for(profile: Profile) -> Self {
        match profile {
            Profile::Cli => Self::Draw,
            _ => Self::Still,
        }
    }
}

const TILE_CLASS: &str = "bm-tile";
const LETTERS_CLASS: &str = "bm-letters";

fn declaration(motion: Motion) -> Option<serde_json::Value> {
    let part = |class: &str, preset: &str| json!({"target": format!(".{class}"), "preset": preset});
    match motion {
        Motion::Draw => {
            let mut letters = part(LETTERS_CLASS, "draw-fill");
            letters["start"] = json!(0.3);
            Some(json!({"duration": 1.4, "parts": [part(TILE_CLASS, "draw-fill"), letters]}))
        }
        Motion::Settle => {
            Some(json!({"duration": 0.8, "parts": [part(LETTERS_CLASS, "settle-rotate")]}))
        }
        Motion::Pulse => {
            let mut letters = part(LETTERS_CLASS, "pulse");
            letters["scale"] = json!(1.12);
            Some(json!({"duration": 0.6, "parts": [letters]}))
        }
        Motion::Still => None,
    }
}

/// `element` (`<name …/>`) with a class and an outline that stays invisible until it draws.
fn marked(element: &str, class: &str) -> Option<String> {
    let fill = element.split_once("fill=\"")?.1.split_once('"')?.0;
    let open = element.strip_suffix("/>")?;
    Some(format!(
        "{open} class=\"{class}\" stroke=\"{fill}\" stroke-width=\"1.5\" stroke-opacity=\"0\"/>"
    ))
}

/// The drawing of a generated mark (the tile, then the letters) with the two elements named.
fn named(mark: &str) -> Option<String> {
    let (head, drawing) = mark.split_once("</title>")?;
    let (tile, rest) = drawing.split_once("/>")?;
    let (letters, tail) = rest.split_once("/>")?;
    Some(format!(
        "{head}</title>{}{}{tail}",
        marked(&format!("{tile}/>"), TILE_CLASS)?,
        marked(&format!("{letters}/>"), LETTERS_CLASS)?
    ))
}

/// The animated copy of a generated mark, or `None` for a still one.
///
/// # Errors
///
/// The text is not a mark `mark:` drew.
pub fn animate(mark: &str, motion: Motion) -> Result<Option<String>, String> {
    let Some(declaration) = declaration(motion) else {
        return Ok(None);
    };
    let animation: Animation =
        serde_json::from_value(declaration).map_err(|error| error.to_string())?;
    let named = named(mark).ok_or("mark.motion: not a generated mark")?;
    animation::render(&named, &animation)
        .map(Some)
        .map_err(|error| error.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MARK: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 64 64\"><title>x</title>\
                        <rect width=\"64\" height=\"64\" fill=\"#0B7285\"/><path fill=\"#FFFFFF\" d=\"M0 0Z\"/></svg>\n";

    #[test]
    fn a_motion_plays_once_and_only_when_motion_is_welcome() {
        for motion in [Motion::Draw, Motion::Settle, Motion::Pulse] {
            let drawn = animate(MARK, motion);
            let Ok(Some(svg)) = drawn else {
                panic!("{motion:?}: {drawn:?}");
            };
            assert!(
                svg.contains("prefers-reduced-motion:no-preference"),
                "{svg}"
            );
            assert!(!svg.contains("infinite"), "{svg}");
            assert!(!animation::unguarded_animation(&svg), "{svg}");
        }
        assert_eq!(animate(MARK, Motion::Still), Ok(None));
    }
}
