//! `brandforge frames`: one self-contained page per animation with frames at even times, to review motion.
//!
//! Port of the pure part of `src/brandforge/sheet.py` (the frame times, the frame SVGs and the page); the writing of
//! `<out>/<asset id>.html` per animated asset stays with the build code, which reads the masters.
//!
//! Each frame is the animated SVG with its animations paused at that time, shown as its own `<img>` (so ids and CSS
//! of one frame cannot touch another). The page has no script and loads nothing.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use crate::animation::{motion_css, prepare, still_css, with_style};
use crate::banner::html_escape;
use crate::model::Animation;
use crate::still::{StillError, freeze};
use crate::timeline::num;

const PAGE_CSS: &str = "body{font:14px system-ui,sans-serif;margin:24px;background:#f4f4f5;color:#18181b}\
main{display:flex;flex-wrap:wrap;gap:12px}figure{margin:0;text-align:center}\
img{display:block;width:160px;height:160px;background:#fff;border:1px solid #d4d4d8}";

/// Why a frame sheet cannot be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SheetError {
    /// One frame of a non-looping animation has no interval to sit in (Python: `ZeroDivisionError`).
    OneFrame,
    /// The animation's stylesheet cannot be frozen.
    Still(StillError),
}

impl From<StillError> for SheetError {
    fn from(error: StillError) -> Self {
        Self::Still(error)
    }
}

impl std::fmt::Display for SheetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OneFrame => {
                f.write_str("a frame sheet of a non-looping animation needs two frames")
            }
            Self::Still(error) => write!(f, "{error:?}"),
        }
    }
}

impl std::error::Error for SheetError {}

/// `count` even times over the duration; a loop leaves out its end, which is its start again.
///
/// # Errors
///
/// A single frame of a non-looping animation.
pub fn frame_times(declared: &Animation, count: u32) -> Result<Vec<f64>, SheetError> {
    let steps = if declared.repeat {
        count
    } else {
        count.saturating_sub(1)
    };
    if count > 0 && steps == 0 {
        return Err(SheetError::OneFrame);
    }
    Ok((0..count)
        .map(|index| declared.duration * f64::from(index) / f64::from(steps))
        .collect())
}

/// A still SVG document that shows the animation at `time`.
///
/// # Errors
///
/// The stylesheet cannot be frozen.
pub fn frame_svg(master: &str, declared: &Animation, time: f64) -> Result<String, StillError> {
    let rules = freeze(&motion_css(declared, master), time)?;
    Ok(with_style(&prepare(master, declared), &rules))
}

fn figure(svg: &str, caption: &str) -> String {
    let data = STANDARD.encode(svg.as_bytes());
    format!(
        "<figure><img src=\"data:image/svg+xml;base64,{data}\" alt=\"{caption}\">\
         <figcaption>{caption}</figcaption></figure>"
    )
}

/// Python's `round(value, 3)`: the nearest multiple of 0.001 of the exact value, ties to even.
fn round3(value: f64) -> f64 {
    format!("{value:.3}").parse().unwrap_or(value)
}

/// The frame sheet of one animation: the frames, then the still frame.
///
/// # Errors
///
/// See [`frame_times`] and [`frame_svg`].
pub fn page(
    asset_id: &str,
    master: &str,
    declared: &Animation,
    count: u32,
) -> Result<String, SheetError> {
    let name = html_escape(asset_id);
    let mut frames = Vec::new();
    for time in frame_times(declared, count)? {
        let caption = format!("{} s", num(round3(time)));
        frames.push(figure(&frame_svg(master, declared, time)?, &caption));
    }
    let rules = still_css(declared, master)?;
    let shown = if rules.is_empty() {
        master.to_owned()
    } else {
        with_style(&prepare(master, declared), &rules)
    };
    frames.push(figure(&shown, "still"));
    let repeat = if declared.repeat { ", loops" } else { "" };
    Ok(format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
         <title>{name}: frames</title><style>{PAGE_CSS}</style></head>\n\
         <body><h1>{name}</h1><p>{} s{repeat}</p>\n\
         <main>\n{}\n</main></body></html>\n",
        num(declared.duration),
        frames.join("\n"),
    ))
}
