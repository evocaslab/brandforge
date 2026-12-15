//! One timeline per target and property: `fade`, `fade-out`, `slide` and `colour` parts as CSS keyframes.
//!
//! Port of `src/brandforge/timeline.py`; `tests/parity_animation.rs` compares it with vectors the Python reference
//! computes. Every part is a segment of the animation's whole duration, so the parts of one target can follow each
//! other (light, hold, leave) and the sequence can loop. Between two segments the value holds; where the next one
//! starts elsewhere, it jumps there.

use std::cmp::Ordering;
use std::fmt::Write as _;

use crate::model::{AnimPart, Preset};

/// A target's own hex `fill` / `stroke` in the master: property and value, in the order the master gives them.
pub type Paint = [(String, String)];

/// Percent of the duration between the two keyframes of an instant change.
const JUMP: f64 = 0.01;
/// The properties the timeline drives, in the order their animations are written.
const CHANNELS: [&str; 3] = ["opacity", "translate", "paint"];

struct Segment {
    start: f64,
    end: f64,
    /// CSS declarations at `start`.
    first: String,
    /// CSS declarations at `end`.
    last: String,
    ease: String,
}

/// The default easing of a timeline preset (`linear` for any other).
#[must_use]
pub const fn default_ease(preset: Preset) -> &'static str {
    match preset {
        Preset::Fade | Preset::Slide => "ease-out",
        Preset::FadeOut => "ease-in",
        _ => "linear",
    }
}

/// A number as short CSS text: four decimals, no trailing zeros, no `-0`.
#[must_use]
pub fn num(value: f64) -> String {
    let text = format!("{value:.4}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text.is_empty() || text == "-0" {
        "0".to_owned()
    } else {
        text.to_owned()
    }
}

fn offset(value: Option<&Vec<f64>>) -> String {
    let at = |index: usize| {
        value
            .and_then(|pair| pair.get(index))
            .copied()
            .unwrap_or(0.0)
    };
    format!("translate:{}px {}px", num(at(0)), num(at(1)))
}

fn paint(colour: Option<&String>, own: &Paint) -> String {
    own.iter()
        .map(|(prop, value)| match colour {
            Some(colour) if !colour.is_empty() => format!("{prop}:{}", colour.to_uppercase()),
            _ => format!("{prop}:{value}"),
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// The declarations at the start and at the end of one part.
fn ends(part: &AnimPart, own: &Paint) -> (String, String) {
    let low = format!("opacity:{}", num(part.opacity.unwrap_or(0.0)));
    match part.preset {
        Preset::Fade => (low, "opacity:1".to_owned()),
        Preset::FadeOut => ("opacity:1".to_owned(), low),
        Preset::Slide => (
            offset(part.from_offset.as_ref()),
            offset(part.to_offset.as_ref()),
        ),
        _ => (
            paint(part.from_colour.as_ref(), own),
            paint(part.to_colour.as_ref(), own),
        ),
    }
}

fn segments(part: &AnimPart, total: f64, own: &Paint) -> Vec<Segment> {
    let end = part.duration.map_or(total, |length| part.start + length);
    let (first, last) = ends(part, own);
    let ease = match part.ease.as_deref() {
        Some(ease) if !ease.is_empty() => ease.to_owned(),
        _ => default_ease(part.preset).to_owned(),
    };
    if !part.back.unwrap_or(false) {
        return vec![Segment {
            start: part.start,
            end,
            first,
            last,
            ease,
        }];
    }
    let middle = f64::midpoint(part.start, end);
    vec![
        Segment {
            start: part.start,
            end: middle,
            first: first.clone(),
            last: last.clone(),
            ease: ease.clone(),
        },
        Segment {
            start: middle,
            end,
            first: last,
            last: first,
            ease,
        },
    ]
}

/// One keyframe: percent, declarations, and the timing function of what follows (empty: none).
type Point = (f64, String, String);

/// Keyframe body for segments in time order that do not overlap.
fn keyframes(segments: &[Segment], total: f64) -> String {
    let mut points: Vec<Point> = Vec::new();
    if let Some(head) = segments.first().filter(|head| head.start > 0.0) {
        points.push((0.0, head.first.clone(), String::new()));
    }
    for segment in segments {
        let at = segment.start / total * 100.0;
        let until = segment.end / total * 100.0;
        if points.last().is_some_and(|last| last.0 >= at - 1e-9) {
            // The previous segment ends where this one starts.
            if let Some((previous, value, _)) = points.pop()
                && value != segment.first
            {
                points.push((previous - JUMP, value, "step-end".to_owned()));
            }
        } else if points.last().is_some_and(|last| last.1 != segment.first)
            && let Some((previous, value, _)) = points.pop()
        {
            points.push((previous, value, "step-end".to_owned()));
        }
        points.push((at, segment.first.clone(), segment.ease.clone()));
        points.push((until, segment.last.clone(), String::new()));
    }
    if let Some(last) = points.last()
        && last.0 < 100.0 - 1e-9
    {
        points.push((100.0, last.1.clone(), String::new()));
    }
    let mut out = String::new();
    for (percent, value, timing) in &points {
        // Writing to a String cannot fail.
        let _ = write!(out, "{}%{{{value}", num(*percent));
        if !timing.is_empty() {
            let _ = write!(out, ";animation-timing-function:{timing}");
        }
        out.push('}');
    }
    out
}

/// `(keyframes, animation shorthands)` for one target's timeline parts, one animation per property.
///
/// `own` is the target's hex `fill` / `stroke` in the master; `name` prefixes the keyframe names.
#[must_use]
pub fn compile_target(
    parts: &[&AnimPart],
    total: f64,
    own: &Paint,
    name: &str,
    repeat: bool,
) -> (String, Vec<String>) {
    let mut frames = String::new();
    let mut uses = Vec::new();
    for channel in CHANNELS {
        let mut chosen: Vec<&AnimPart> = parts
            .iter()
            .copied()
            .filter(|part| part.preset.channel() == Some(channel))
            .collect();
        if chosen.is_empty() {
            continue;
        }
        chosen.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(Ordering::Equal));
        let all: Vec<Segment> = chosen
            .iter()
            .flat_map(|part| segments(part, total, own))
            .collect();
        let initial = channel.chars().next().unwrap_or_default();
        let full = format!("{name}{initial}");
        // Writing to a String cannot fail.
        let _ = write!(frames, "@keyframes {full}{{{}}}", keyframes(&all, total));
        uses.push(format!(
            "{full} {}s linear{} both",
            num(total),
            if repeat { " infinite" } else { "" }
        ));
    }
    (frames, uses)
}
