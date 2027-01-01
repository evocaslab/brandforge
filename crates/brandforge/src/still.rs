//! One moment of an animation stylesheet, as written by `animation::css`.
//!
//! Port of `src/brandforge/still.py`; `tests/parity_animation.rs` compares it with vectors the Python reference
//! computes. `static_rules` computes what each target looks like at a time and writes it as plain CSS, so it also
//! holds where nothing animates (reduced motion, a renderer without CSS animation). `freeze` keeps the animations and
//! pauses them at a time, which leaves the easing to the browser that shows the frame.
//!
//! Python raises where the stylesheet is not one `animation::css` wrote; here that is a [`StillError`]. Digits are
//! ASCII only (Python's `\d` and `float()` also take other scripts' digits).

use std::fmt::{self, Write as _};
use std::sync::LazyLock;

use indexmap::IndexMap;
use regex::{Captures, Regex};

use crate::text::{SPACE, WORD, strip};
use crate::timeline::num;

const TIMING: &str = "animation-timing-function";

type Pattern = LazyLock<Option<Regex>>;

static KEYFRAMES: Pattern = LazyLock::new(|| {
    Regex::new(&format!(
        r"@keyframes{SPACE}+(?P<name>(?:{WORD}|-)+)\{{(?P<body>(?:[^{{}}]|\{{[^{{}}]*\}})*)\}}"
    ))
    .ok()
});
static FRAME: Pattern = LazyLock::new(|| Regex::new(r"(?P<head>[^{}]+)\{(?P<body>[^{}]*)\}").ok());
/// One item of an `animation:` list as `animation::css` writes it: name, duration, easing, delay, iterations.
static USE: Pattern = LazyLock::new(|| {
    Regex::new(&format!(
        r"(?P<name>(?:{WORD}|-)+) (?P<length>[0-9.]+)s (?P<ease>[A-Za-z-]+(?:\([^)]*\))?)(?: (?P<delay>-?[0-9.]+)s)?(?P<count> infinite| [0-9]+)? both"
    ))
    .ok()
});

/// The reason a stylesheet could not be read as one `animation::css` wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StillError(pub String);

impl fmt::Display for StillError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for StillError {}

fn fail<T>(message: impl Into<String>) -> Result<T, StillError> {
    Err(StillError(message.into()))
}

fn number(text: &str) -> Result<f64, StillError> {
    match strip(text).parse() {
        Ok(value) => Ok(value),
        Err(_) => fail(format!("could not convert string to float: {text:?}")),
    }
}

fn group<'t>(captures: &Captures<'t>, name: &str) -> &'t str {
    captures.name(name).map_or("", |found| found.as_str())
}

/// Where a cubic Bezier easing is at `progress` (the x axis), the control points `x1 y1 x2 y2`.
fn bezier(points: [f64; 4], progress: f64) -> f64 {
    let [x1, y1, x2, y2] = points;
    let at = |s: f64, a: f64, b: f64| {
        3.0 * (1.0 - s).powf(2.0) * s * a + 3.0 * (1.0 - s) * s.powf(2.0) * b + s.powf(3.0)
    };
    let (mut low, mut high) = (0.0_f64, 1.0_f64);
    for _ in 0..40 {
        // x grows with s, so bisect for the s whose x is the progress.
        let middle = f64::midpoint(low, high);
        if at(middle, x1, x2) < progress {
            low = middle;
        } else {
            high = middle;
        }
    }
    // Rounded to six places, so halves round the same way everywhere.
    let y = at(low, y1, y2);
    format!("{y:.6}").parse().unwrap_or(y)
}

fn named_bezier(name: &str) -> [f64; 4] {
    match name {
        "ease" => [0.25, 0.1, 0.25, 1.0],
        "ease-in" => [0.42, 0.0, 1.0, 1.0],
        "ease-out" => [0.0, 0.0, 0.58, 1.0],
        "ease-in-out" => [0.42, 0.0, 0.58, 1.0],
        _ => [0.0, 0.0, 1.0, 1.0], // linear, and any name CSS does not know
    }
}

fn eased(ease: &str, progress: f64) -> Result<f64, StillError> {
    if progress <= 0.0 || progress >= 1.0 {
        return Ok(progress.clamp(0.0, 1.0));
    }
    let lower = ease.to_lowercase(); // CSS keywords ignore case
    let (name, args) = lower.split_once('(').unwrap_or((&lower, ""));
    let name = strip(name);
    let values: Vec<&str> = args.trim_end_matches(')').split(',').map(strip).collect();
    if name == "step-start" || name == "step-end" {
        return Ok(if name == "step-start" { 1.0 } else { 0.0 });
    }
    let first = values.first().copied().unwrap_or("");
    if name == "steps" {
        let digits = !first.is_empty() && first.bytes().all(|b| b.is_ascii_digit());
        let jumps: f64 = if digits { number(first)? } else { 0.0 };
        if jumps == 0.0 {
            return Ok(progress); // not valid CSS: show plain progress
        }
        let start = values
            .get(1)
            .is_some_and(|word| matches!(*word, "start" | "jump-start"));
        let whole = (progress * jumps).floor() + if start { 1.0 } else { 0.0 };
        return Ok(whole / jumps);
    }
    let points = if name == "cubic-bezier" {
        let parsed = values
            .iter()
            .map(|value| number(value))
            .collect::<Result<Vec<f64>, _>>()?;
        match <[f64; 4]>::try_from(parsed) {
            Ok(points) => points,
            Err(_) => return fail("cubic-bezier needs four numbers"),
        }
    } else {
        named_bezier(name)
    };
    Ok(bezier(points, progress))
}

fn rgb(colour: &str) -> Result<[f64; 3], StillError> {
    let digits = colour.strip_prefix('#').unwrap_or(colour);
    let digits: String = if digits.len() == 3 {
        digits.chars().flat_map(|c| [c, c]).collect()
    } else {
        digits.to_owned()
    };
    let channel = |at: usize| {
        digits
            .get(at..at + 2)
            .and_then(|pair| u8::from_str_radix(pair, 16).ok())
            .map(f64::from)
    };
    match (channel(0), channel(2), channel(4)) {
        (Some(r), Some(g), Some(b)) => Ok([r, g, b]),
        _ => fail(format!("not a hex colour: {colour:?}")),
    }
}

/// The spans of `-?(?:\d+(?:\.\d+)?|\.\d+)` and of `#` plus exactly six or three hex digits: the values of a
/// declaration that blend. (The pattern has a look-ahead, which the `regex` crate lacks.)
fn value_spans(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let digits_from = |mut at: usize, hex: bool| {
        while bytes.get(at).is_some_and(|b| {
            if hex {
                b.is_ascii_hexdigit()
            } else {
                b.is_ascii_digit()
            }
        }) {
            at += 1;
        }
        at
    };
    let mut spans = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let found = match bytes.get(at) {
            Some(b'#') => {
                let end = digits_from(at + 1, true);
                matches!(end - at - 1, 3 | 6).then_some(end)
            }
            Some(_) => {
                let digits = if bytes.get(at) == Some(&b'-') {
                    at + 1
                } else {
                    at
                };
                let whole = digits_from(digits, false);
                let fraction = |from: usize| {
                    let end = digits_from(from + 1, false);
                    (bytes.get(from) == Some(&b'.') && end > from + 1).then_some(end)
                };
                if whole > digits {
                    Some(fraction(whole).unwrap_or(whole))
                } else {
                    fraction(digits)
                }
            }
            None => None,
        };
        if let Some(end) = found {
            spans.push((at, end));
            at = end;
        } else {
            at += 1;
        }
    }
    spans
}

/// `text` with each value replaced by `*`.
fn template(text: &str) -> String {
    let mut out = String::new();
    let mut done = 0;
    for (start, end) in value_spans(text) {
        out.push_str(text.get(done..start).unwrap_or(""));
        out.push('*');
        done = end;
    }
    out.push_str(text.get(done..).unwrap_or(""));
    out
}

/// Two values of one property, `share` of the way: numbers and hex colours blend, anything else holds.
fn mix(first: &str, last: &str, share: f64) -> Result<String, StillError> {
    if first == last || template(first) != template(last) {
        return Ok(if share >= 1.0 { last } else { first }.to_owned());
    }
    let ends: Vec<&str> = value_spans(last)
        .into_iter()
        .filter_map(|(start, end)| last.get(start..end))
        .collect();
    let mut out = String::new();
    let mut done = 0;
    for (found, (start, end)) in value_spans(first).into_iter().enumerate() {
        out.push_str(first.get(done..start).unwrap_or(""));
        let a = first.get(start..end).unwrap_or("");
        let b = ends.get(found).copied().unwrap_or("");
        if a.starts_with('#') {
            out.push('#');
            for (x, y) in rgb(a)?.into_iter().zip(rgb(b)?) {
                // An overshooting easing goes past both ends; a colour cannot.
                let channel = (x + (y - x) * share).round_ties_even().clamp(0.0, 255.0);
                let channel = format!("{channel:.0}").parse::<u8>().unwrap_or(0);
                // Writing to a String cannot fail.
                let _ = write!(out, "{channel:02X}");
            }
        } else {
            let (a, b) = (number(a)?, number(b)?);
            out.push_str(&num(a + (b - a) * share));
        }
        done = end;
    }
    out.push_str(first.get(done..).unwrap_or(""));
    Ok(out)
}

type Declarations = IndexMap<String, String>;
/// Offset 0..1 and declarations of one keyframe.
type Frame = (f64, Declarations);

/// (offset 0..1, declarations) of one `@keyframes` body, in time order.
fn frames(body: &str) -> Result<Vec<Frame>, StillError> {
    let mut out: Vec<Frame> = Vec::new();
    let Some(frame) = FRAME.as_ref() else {
        return fail("keyframe pattern");
    };
    for found in frame.captures_iter(body) {
        let mut values = Declarations::new();
        for item in group(&found, "body")
            .split(';')
            .filter(|item| !item.is_empty())
        {
            let Some((prop, value)) = item.split_once(':') else {
                return fail(format!("not a declaration: {item:?}"));
            };
            values.insert(prop.to_owned(), value.to_owned());
        }
        for selector in group(&found, "head").split(',') {
            let word = strip(selector);
            let offset = match word {
                "from" => 0.0,
                "to" => 1.0,
                _ => number(word.strip_suffix('%').unwrap_or(word))? / 100.0,
            };
            out.push((offset, values.clone()));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(out)
}

/// Where one animation is in its iteration at `time` (fill mode `both`; an iteration's end counts as 1).
fn progress(item: &Captures<'_>, time: f64) -> Result<f64, StillError> {
    let delay = match item.name("delay") {
        Some(found) => number(found.as_str())?,
        None => 0.0,
    };
    let length = number(group(item, "length"))?;
    if length == 0.0 {
        return fail("float division by zero");
    }
    let elapsed = (time - delay) / length;
    let count = strip(item.name("count").map_or(" 1", |found| found.as_str()));
    let most = if count == "infinite" {
        f64::INFINITY
    } else {
        number(count)?
    };
    let elapsed = elapsed.max(0.0).min(most);
    if elapsed <= 0.0 {
        return Ok(0.0);
    }
    let part = elapsed % 1.0;
    Ok(if (1e-9..=1.0 - 1e-9).contains(&part) {
        part
    } else {
        1.0
    })
}

/// One property at `progress`: its value in the frames that set it, blended between the two around that point.
fn sample(frames: &[Frame], ease: &str, progress: f64) -> Result<Declarations, StillError> {
    let mut props: Vec<&String> = Vec::new();
    for (_, values) in frames {
        for prop in values.keys() {
            if prop != TIMING && !props.contains(&prop) {
                props.push(prop);
            }
        }
    }
    let mut out = Declarations::new();
    for prop in props {
        // (offset, value, the frame's own timing function)
        let stops: Vec<(f64, &str, Option<&str>)> = frames
            .iter()
            .filter_map(|(at, values)| {
                values
                    .get(prop)
                    .map(|value| (*at, value.as_str(), values.get(TIMING).map(String::as_str)))
            })
            .collect();
        let index = stops
            .iter()
            .rposition(|stop| stop.0 <= progress + 1e-9)
            .unwrap_or(0);
        let Some(&(at, value, timing)) = stops.get(index) else {
            continue;
        };
        let Some(&(until, following, _)) = stops.get(index + 1) else {
            out.insert(prop.clone(), value.to_owned());
            continue;
        };
        let share = eased(timing.unwrap_or(ease), (progress - at) / (until - at))?;
        out.insert(prop.clone(), mix(value, following, share)?);
    }
    Ok(out)
}

/// `target{property:value}` rules that show the animated targets as they are at `time` seconds.
///
/// `css` is the content of the `no-preference` block without replay copies. As in CSS, the last `animation:` rule of a
/// selector wins, and within its list the last animation that drives a property.
///
/// # Errors
///
/// When `css` is not a stylesheet `animation::css` wrote: a keyframes name that is missing, a number that is none.
pub fn static_rules(css: &str, time: f64) -> Result<String, StillError> {
    let (Some(keyframes), Some(rule), Some(item)) =
        (KEYFRAMES.as_ref(), FRAME.as_ref(), USE.as_ref())
    else {
        return fail("pattern");
    };
    let mut by_name: IndexMap<String, Vec<Frame>> = IndexMap::new();
    for found in keyframes.captures_iter(css) {
        by_name.insert(
            group(&found, "name").to_owned(),
            frames(group(&found, "body"))?,
        );
    }
    let mut animations: IndexMap<String, String> = IndexMap::new();
    let mut origins: IndexMap<String, String> = IndexMap::new();
    let rest = keyframes.replace_all(css, "");
    for found in rule.captures_iter(&rest) {
        let (selector, body) = (group(&found, "head"), group(&found, "body"));
        if body.starts_with("animation:") {
            animations.insert(selector.to_owned(), body.to_owned());
        } else {
            origins.insert(selector.to_owned(), body.to_owned());
        }
    }
    let mut out = String::new();
    for (selector, body) in &animations {
        let mut values = Declarations::new();
        for used in item.captures_iter(body) {
            let name = group(&used, "name");
            let Some(frames) = by_name.get(name) else {
                return fail(format!("no keyframes named {name:?}"));
            };
            let at = progress(&used, time)?;
            values.extend(sample(frames, group(&used, "ease"), at)?);
        }
        let mut declarations: Vec<String> = values
            .iter()
            .map(|(prop, value)| format!("{prop}:{value}"))
            .collect();
        if values.contains_key("transform")
            && let Some(origin) = origins.get(selector)
        {
            declarations.insert(0, origin.clone());
        }
        let _ = write!(out, "{selector}{{{}}}", declarations.join(";"));
    }
    Ok(out)
}

/// The same stylesheet with every animation paused at `time` seconds.
///
/// # Errors
///
/// When a delay is not a number.
pub fn freeze(css: &str, time: f64) -> Result<String, StillError> {
    let Some(item) = USE.as_ref() else {
        return fail("pattern");
    };
    let mut out = String::new();
    let mut done = 0;
    for used in item.captures_iter(css) {
        let Some(whole) = used.get(0) else { continue };
        out.push_str(css.get(done..whole.start()).unwrap_or(""));
        let delay = match used.name("delay") {
            Some(found) => number(found.as_str())?,
            None => 0.0,
        };
        let _ = write!(
            out,
            "{} {}s {} {}s{} both paused",
            group(&used, "name"),
            group(&used, "length"),
            group(&used, "ease"),
            num(delay - time),
            group(&used, "count"),
        );
        done = whole.end();
    }
    out.push_str(css.get(done..).unwrap_or(""));
    Ok(out)
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "test code")]
mod tests {
    use super::mix;

    #[test]
    fn an_overshoot_stays_inside_the_colour_range() {
        assert_eq!(mix("#FF0000", "#00FF00", 1.5).unwrap(), "#00FF00");
        assert_eq!(mix("#FF0000", "#00FF00", -0.5).unwrap(), "#FF0000");
    }
}
