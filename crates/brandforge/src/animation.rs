//! Animation presets: turn the `animation:` block of an asset into CSS inside a copy of the master SVG.
//!
//! Port of `src/brandforge/animation.py`; `tests/parity_animation.rs` compares every public function with vectors the
//! Python reference computes. The master stays the still frame unless the animation picks one with `still`. `render`
//! returns the animated SVG: one `<style>` whose every animation lives in
//! `@media (prefers-reduced-motion: no-preference)`, so the default (and the reduced-motion) look is the master
//! itself. The older presets end on the master's own pose; with `fade-out`, `slide` or `colour` the declaration says
//! where it ends.
//!
//! Elements are found with the regular expressions of the Python code, so a tag is whatever they match, not what an
//! XML parser reads. The `regex` crate has no look-around: the look-behinds are checked by hand.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::sync::LazyLock;

use regex::{Captures, Regex};

use crate::model::{AnimPart, Animation, Direction, Preset, Replay, SpinEnd, Still};
use crate::still::{self, StillError};
use crate::svgtools::is_word;
use crate::text::{SPACE, WORD, py_repr, split_words};
use crate::timeline::{self, num};

const DRAWABLE: [&str; 7] = [
    "path", "circle", "ellipse", "line", "polyline", "polygon", "rect",
];
const DEFAULT_PULSE_SCALE: f64 = 1.08;
const DEFAULT_SETTLE_ANGLE: f64 = -30.0;
const EASE_IN_QUAD: &str = "cubic-bezier(.11,0,.5,0)";
const EASE_OUT_QUAD: &str = "cubic-bezier(.5,1,.89,1)";
pub const LOADER_FILE: &str = "brandforge-animate.js";
/// `draw-fill`: the outline draws (first 64 % of the part), the fill comes in (from 52 %, 28 % long), the outline
/// leaves.
const DRAW_FILL_STEPS: [(f64, f64); 3] = [(0.0, 0.64), (0.52, 0.28), (0.76, 0.24)];

type Pattern = LazyLock<Option<Regex>>;

static HEX: Pattern = LazyLock::new(|| Regex::new(r"^#(?:[0-9A-Fa-f]{3}){1,2}\z").ok());
static TAG: Pattern = LazyLock::new(|| {
    Regex::new(&format!(
        r"<(?P<name>[A-Za-z][\p{{L}}\p{{N}}_:-]*)(?P<attrs>(?:{SPACE}[^<>]*?)?)(?P<close>/?)>"
    ))
    .ok()
});
static REDUCED_BLOCK: Pattern = LazyLock::new(|| {
    Regex::new(&format!(
        r"@media{SPACE}*\({SPACE}*prefers-reduced-motion{SPACE}*:{SPACE}*(?P<mode>no-preference|reduce){SPACE}*\){SPACE}*\{{"
    ))
    .ok()
});
static KEYFRAMES: Pattern = LazyLock::new(|| {
    Regex::new(&format!(
        r"@keyframes{SPACE}+(?:{WORD}|-)+{SPACE}*\{{(?:[^{{}}]|\{{[^{{}}]*\}})*\}}"
    ))
    .ok()
});
static RESET: Pattern =
    LazyLock::new(|| Regex::new(&format!(r"animation(?:-name)?{SPACE}*:{SPACE}*none")).ok());
static ANIMATION: Pattern =
    LazyLock::new(|| Regex::new(&format!(r"animation(?:-name)?{SPACE}*:")).ok());
static ANIMATION_NAME: Pattern = LazyLock::new(|| {
    Regex::new(&format!(
        r"animation(?:-name)?{SPACE}*:{SPACE}*(?P<name>[A-Za-z_](?:{WORD}|-)*)"
    ))
    .ok()
});
static BRACED: Pattern = LazyLock::new(|| Regex::new(r"\{(?P<body>[^{}]*)\}").ok());
static PROPERTY: Pattern =
    LazyLock::new(|| Regex::new(&format!(r"(?P<prop>(?:{WORD}|-)+){SPACE}*:")).ok());

/// The attributes the code reads, each with its pattern: the look-behind `(?<![\w:-])` is checked in `attribute`.
static ATTRIBUTES: LazyLock<Vec<(&'static str, Option<Regex>)>> = LazyLock::new(|| {
    [
        "id",
        "class",
        "stroke",
        "stroke-width",
        "stroke-opacity",
        "fill",
    ]
    .into_iter()
    .map(|name| {
        let pattern =
            format!(r#"{name}{SPACE}*={SPACE}*(?:"(?P<double>[^"]*)"|'(?P<single>[^']*)')"#);
        (name, Regex::new(&pattern).ok())
    })
    .collect()
});

/// The next char boundary after `at`.
fn after(text: &str, at: usize) -> usize {
    at + text
        .get(at..)
        .and_then(|rest| rest.chars().next())
        .map_or(1, char::len_utf8)
}

/// The first match of `pattern` whose start `accept` allows (`re.search` with a look-behind).
fn search<'t>(
    pattern: &Regex,
    text: &'t str,
    accept: impl Fn(usize) -> bool,
) -> Option<Captures<'t>> {
    let mut at = 0;
    while at <= text.len() {
        let found = pattern.captures_at(text, at)?;
        let start = found.get(0)?.start();
        if accept(start) {
            return Some(found);
        }
        at = after(text, start);
    }
    None
}

/// `(?<![\w-])` at `at`.
fn not_after_name(text: &str, at: usize) -> bool {
    text.get(..at)
        .and_then(|before| before.chars().next_back())
        .is_none_or(|c| c != '-' && !is_word(c))
}

fn attribute(attrs: &str, name: &str) -> Option<String> {
    let (_, pattern) = ATTRIBUTES.iter().find(|(known, _)| *known == name)?;
    let found = search(pattern.as_ref()?, attrs, |start| {
        attrs
            .get(..start)
            .and_then(|before| before.chars().next_back())
            .is_none_or(|c| c != '-' && c != ':' && !is_word(c))
    })?;
    let value = found.name("double").or_else(|| found.name("single"))?;
    Some(value.as_str().to_owned())
}

fn selects(attrs: &str, selector: &str) -> bool {
    let mut chars = selector.chars();
    let first = chars.next();
    let wanted = chars.as_str();
    if first == Some('#') {
        attribute(attrs, "id").as_deref() == Some(wanted)
    } else {
        let classes = attribute(attrs, "class").unwrap_or_default();
        split_words(&classes).any(|class| class == wanted)
    }
}

/// Every tag in `text`: its name, its attributes, its `/` and where it starts.
struct Tag<'t> {
    name: &'t str,
    attrs: &'t str,
    close: &'t str,
    start: usize,
}

fn tags(text: &str) -> Vec<Tag<'_>> {
    let Some(pattern) = TAG.as_ref() else {
        return Vec::new();
    };
    pattern
        .captures_iter(text)
        .filter_map(|found| {
            Some(Tag {
                name: found.name("name")?.as_str(),
                attrs: found.name("attrs")?.as_str(),
                close: found.name("close")?.as_str(),
                start: found.get(0)?.start(),
            })
        })
        .collect()
}

/// True when every element the selector matches carries the stroke attributes `draw-fill` animates.
fn all_stroked(text: &str, selector: &str) -> bool {
    tags(text)
        .iter()
        .filter(|tag| selects(tag.attrs, selector))
        .all(|tag| {
            attribute(tag.attrs, "stroke").is_some_and(|value| !value.is_empty())
                && attribute(tag.attrs, "stroke-width").is_some_and(|value| !value.is_empty())
                && attribute(tag.attrs, "stroke-opacity").as_deref() == Some("0")
        })
}

/// Element names (`circle`, `g`, ...) of every element the selector (`#id` or `.class`) matches.
#[must_use]
pub fn target_tags(text: &str, selector: &str) -> Vec<String> {
    tags(text)
        .iter()
        .filter(|tag| selects(tag.attrs, selector))
        .map(|tag| tag.name.to_owned())
        .collect()
}

/// Per element the selector matches: its own hex `fill` and `stroke` attributes, upper case.
fn paints(text: &str, selector: &str) -> Vec<Vec<(String, String)>> {
    let is_hex = |value: &str| HEX.as_ref().is_some_and(|hex| hex.is_match(value));
    tags(text)
        .iter()
        .filter(|tag| selects(tag.attrs, selector))
        .map(|tag| {
            ["fill", "stroke"]
                .into_iter()
                .filter_map(|prop| {
                    let value = attribute(tag.attrs, prop)?;
                    (!value.is_empty() && is_hex(&value))
                        .then(|| (prop.to_owned(), value.to_uppercase()))
                })
                .collect()
        })
        .collect()
}

fn unique_targets(animation: &Animation, only: impl Fn(&AnimPart) -> bool) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for part in animation.parts.iter().filter(|part| only(part)) {
        if !out.contains(&part.target.as_str()) {
            out.push(&part.target);
        }
    }
    out
}

fn timeline_problems(master: &str, animation: &Animation) -> Vec<String> {
    let mut out = Vec::new();
    for target in unique_targets(animation, |part| part.preset == Preset::Colour) {
        let found = paints(master, target);
        if let Some(first) = found.first()
            && (first.is_empty() || found.iter().any(|paint| paint != first))
        {
            out.push(format!(
                "animation target {}: colour needs a hex `fill` or `stroke` attribute on the element itself, the \
                 same on every element it matches",
                py_repr(target)
            ));
        }
    }
    let all = tags(master);
    let mut claimed: HashMap<usize, &str> = HashMap::new();
    for target in unique_targets(animation, |_| true) {
        for tag in all.iter().filter(|tag| selects(tag.attrs, target)) {
            let other = *claimed.entry(tag.start).or_insert(target);
            if other != target {
                out.push(format!(
                    "animation targets {} and {} match the same element; use one selector",
                    py_repr(other),
                    py_repr(target)
                ));
                break;
            }
        }
    }
    out
}

fn length_of(part: &AnimPart, total: f64) -> f64 {
    part.duration
        .unwrap_or_else(|| (total - part.start).max(0.001))
}

/// What is wrong with the declaration against this master: missing targets, impossible timing, bad kinds.
#[must_use]
pub fn problems(master: &str, animation: &Animation) -> Vec<String> {
    let mut out = Vec::new();
    for part in &animation.parts {
        let kinds = target_tags(master, &part.target);
        let target = py_repr(&part.target);
        let draws = matches!(part.preset, Preset::DrawIn | Preset::DrawFill);
        if kinds.is_empty() {
            out.push(format!(
                "animation target {target} matches no element in the master"
            ));
        } else if draws && kinds.iter().any(|kind| !DRAWABLE.contains(&kind.as_str())) {
            out.push(format!(
                "animation target {target}: {} needs shapes (path, circle, ...), not groups",
                part.preset.name()
            ));
        } else if part.preset == Preset::DrawFill && !all_stroked(master, &part.target) {
            out.push(format!(
                "animation target {target}: draw-fill needs `stroke`, `stroke-width` and `stroke-opacity=\"0\"` on \
                 every shape (the stroke is the outline that draws, in the fill colour)"
            ));
        }
        if part.preset == Preset::Spin && part.end != Some(SpinEnd::Idle) {
            let length = length_of(part, animation.duration);
            if part.spin_up.unwrap_or(0.0) + part.settle.unwrap_or(0.0) > length + 1e-9 {
                out.push(format!(
                    "animation target {target}: spin_up + settle is longer than the part"
                ));
            }
        }
    }
    if animation.uses_timeline() {
        out.extend(timeline_problems(master, animation));
    }
    out
}

fn origin(part: &AnimPart) -> String {
    match part.origin.as_deref() {
        Some([x, y]) => format!(
            "transform-box:view-box;transform-origin:{}px {}px",
            num(*x),
            num(*y)
        ),
        _ => "transform-box:fill-box;transform-origin:center".to_owned(),
    }
}

/// `value or default`: a zero counts as missing, as in Python.
fn or_default(value: Option<f64>, default: f64) -> f64 {
    value.filter(|value| *value != 0.0).unwrap_or(default)
}

fn sign_of(part: &AnimPart) -> f64 {
    if part.direction == Some(Direction::Ccw) {
        -1.0
    } else {
        1.0
    }
}

/// Keyframe body of a spin that ends at rest on a whole number of turns.
fn spin_frames(part: &AnimPart, length: f64) -> String {
    let sign = sign_of(part);
    let speed = or_default(part.speed, 1.0);
    let up = part.spin_up.unwrap_or(0.0);
    let down = if part.end == Some(SpinEnd::Idle) {
        0.0
    } else {
        part.settle.unwrap_or(0.0)
    };
    let cruise = (length - up - down).max(0.0);
    let turns = speed * (up / 2.0 + cruise + down / 2.0);
    let whole = turns.round_ties_even().max(1.0);
    let scale = if turns == 0.0 { 1.0 } else { whole / turns };
    let a1 = sign * speed * up / 2.0 * scale * 360.0;
    let a2 = a1 + sign * speed * cruise * scale * 360.0;
    let a3 = sign * whole * 360.0;
    let t1 = up / length * 100.0;
    let t2 = (up + cruise) / length * 100.0;
    let ease_in = if up == 0.0 {
        String::new()
    } else {
        format!(";animation-timing-function:{EASE_IN_QUAD}")
    };
    let mut frames = vec![format!("0%{{transform:rotate(0deg){ease_in}}}")];
    if up != 0.0 {
        frames.push(format!(
            "{}%{{transform:rotate({}deg);animation-timing-function:linear}}",
            num(t1),
            num(a1)
        ));
    }
    if down != 0.0 {
        frames.push(format!(
            "{}%{{transform:rotate({}deg);animation-timing-function:{EASE_OUT_QUAD}}}",
            num(t2),
            num(a2)
        ));
    }
    frames.push(format!("100%{{transform:rotate({}deg)}}", num(a3)));
    frames.concat()
}

fn default_ease(preset: Preset) -> &'static str {
    match preset {
        Preset::DrawIn | Preset::Fade => "ease-out",
        Preset::SettleRotate => "cubic-bezier(.2,.8,.2,1)",
        Preset::Pulse => "ease-in-out",
        _ => "linear",
    }
}

/// `(keyframes, animation list item)` of one part, `None` for a preset the timeline compiles. `suffix` renames the
/// keyframes for the replay copy.
fn part_css(index: usize, part: &AnimPart, total: f64, suffix: &str) -> Option<(String, String)> {
    let name = format!("bk{index}{suffix}");
    let length = length_of(part, total);
    let ease = match part.ease.as_deref() {
        Some(ease) if !ease.is_empty() => ease,
        _ => default_ease(part.preset),
    };
    let delay = format!("{}s", num(part.start));
    let plain = |frames: String| {
        let item = format!("{name} {}s {ease} {delay} both", num(length));
        Some((format!("@keyframes {name}{{{frames}}}"), item))
    };
    match part.preset {
        Preset::DrawIn => plain(
            "from{stroke-dasharray:1;stroke-dashoffset:1}to{stroke-dasharray:1;stroke-dashoffset:0}"
                .to_owned(),
        ),
        Preset::DrawFill => Some(draw_fill(&name, part, length)),
        Preset::Fade => plain("from{opacity:0}to{opacity:1}".to_owned()),
        Preset::SettleRotate => {
            let angle = part.from_angle.unwrap_or(DEFAULT_SETTLE_ANGLE);
            plain(format!(
                "from{{transform:rotate({}deg)}}to{{transform:rotate(0deg)}}",
                num(angle)
            ))
        }
        Preset::Pulse => {
            let count = or_default(part.count.map(f64::from), 1.0);
            let peak = or_default(part.scale, DEFAULT_PULSE_SCALE);
            let frames = format!(
                "0%,100%{{transform:scale(1)}}50%{{transform:scale({})}}",
                num(peak)
            );
            let item = format!(
                "{name} {}s {ease} {delay} {count} both",
                num(length / count),
                count = num(count)
            );
            Some((format!("@keyframes {name}{{{frames}}}"), item))
        }
        Preset::Spin => {
            if part.end == Some(SpinEnd::Idle) {
                return Some(idle_spin(&name, part));
            }
            let item = format!("{name} {}s linear {delay} both", num(length));
            Some((
                format!("@keyframes {name}{{{}}}", spin_frames(part, length)),
                item,
            ))
        }
        Preset::FadeOut | Preset::Slide | Preset::Colour => None,
    }
}

/// Outline draws, the fill fades in, the outline fades out: three animations on one element, ending on the still.
fn draw_fill(name: &str, part: &AnimPart, length: f64) -> (String, String) {
    let ease = match part.ease.as_deref() {
        Some(ease) if !ease.is_empty() => ease,
        _ => default_ease(Preset::DrawIn),
    };
    let keyframes = format!(
        "@keyframes {name}d{{from{{stroke-dasharray:1;stroke-dashoffset:1;stroke-opacity:1}}\
         to{{stroke-dasharray:1;stroke-dashoffset:0;stroke-opacity:1}}}}\
         @keyframes {name}f{{from{{fill-opacity:0}}to{{fill-opacity:1}}}}\
         @keyframes {name}o{{from{{stroke-opacity:1}}to{{stroke-opacity:0}}}}"
    );
    let easing = [ease, "ease-out", "linear"];
    let uses: Vec<String> = ["d", "f", "o"]
        .into_iter()
        .zip(easing)
        .zip(DRAW_FILL_STEPS)
        .map(|((suffix, curve), (at, share))| {
            format!(
                "{name}{suffix} {}s {curve} {}s both",
                num(share * length),
                num(part.start + at * length)
            )
        })
        .collect();
    (keyframes, uses.join(","))
}

fn idle_spin(name: &str, part: &AnimPart) -> (String, String) {
    let sign = sign_of(part);
    let speed = or_default(part.speed, 1.0);
    let up = part.spin_up.unwrap_or(0.0);
    let reach = sign * speed * up / 2.0 * 360.0;
    let delay = part.start;
    let mut frames = format!(
        "@keyframes {name}{{from{{transform:rotate(0deg)}}to{{transform:rotate({}deg)}}}}",
        num(reach)
    );
    // Writing to a String cannot fail.
    let _ = write!(
        frames,
        "@keyframes {name}i{{from{{transform:rotate({}deg)}}to{{transform:rotate({}deg)}}}}",
        num(reach),
        num(reach + sign * 360.0)
    );
    let mut items = Vec::new();
    if up != 0.0 {
        items.push(format!(
            "{name} {}s {EASE_IN_QUAD} {}s both",
            num(up),
            num(delay)
        ));
    }
    items.push(format!(
        "{name}i {}s linear {}s infinite both",
        num(1.0 / speed),
        num(delay + up)
    ));
    (frames, items.join(","))
}

/// The keyframes and the one `animation:` rule of a target, for `rule` (the target or its replay selectors).
fn target_css(
    target: &str,
    animation: &Animation,
    master: &str,
    suffix: &str,
    rule: &str,
) -> String {
    let chosen: Vec<(usize, &AnimPart)> = animation
        .parts
        .iter()
        .enumerate()
        .filter(|(_, part)| part.target == target)
        .collect();
    let Some(&(first, _)) = chosen.first() else {
        return String::new();
    };
    let mut keyframes = String::new();
    let mut uses = Vec::new();
    for &(index, part) in &chosen {
        if part.preset.channel().is_none()
            && let Some((frames, item)) = part_css(index, part, animation.duration, suffix)
        {
            keyframes.push_str(&frames);
            uses.push(item);
        }
    }
    let own = paints(master, target)
        .into_iter()
        .next()
        .unwrap_or_default();
    let parts: Vec<&AnimPart> = chosen.iter().map(|&(_, part)| part).collect();
    let (frames, more) = timeline::compile_target(
        &parts,
        animation.duration,
        &own,
        &format!("bk{first}{suffix}"),
        animation.repeat,
    );
    uses.extend(more);
    format!("{keyframes}{frames}{rule}{{animation:{}}}", uses.join(","))
}

fn replay_name(mode: Replay) -> &'static str {
    match mode {
        Replay::Hover => "hover",
        Replay::Focus => "focus",
    }
}

fn replay_selectors(animation: &Animation, target: &str) -> String {
    animation
        .replay
        .iter()
        .map(|mode| format!("svg:{} {target}", replay_name(*mode)))
        .collect::<Vec<_>>()
        .join(",")
}

fn origins(animation: &Animation) -> Vec<String> {
    animation
        .parts
        .iter()
        .filter(|part| {
            matches!(
                part.preset,
                Preset::SettleRotate | Preset::Spin | Preset::Pulse
            )
        })
        .map(|part| format!("{}{{{}}}", part.target, origin(part)))
        .collect()
}

/// The stylesheet of an animation with a shared timeline: one `animation:` list per target.
fn timeline_css(animation: &Animation, master: &str) -> String {
    let mut base = String::new();
    let mut replay = String::new();
    for target in unique_targets(animation, |_| true) {
        base.push_str(&target_css(target, animation, master, "", target));
        if !animation.replay.is_empty() {
            let selectors = replay_selectors(animation, target);
            replay.push_str(&target_css(target, animation, master, "r", &selectors));
        }
    }
    format!(
        "@media (prefers-reduced-motion:no-preference){{{}{base}{replay}}}",
        origins(animation).concat()
    )
}

/// The keyframes and the one `rule` of the presets on `target`.
fn presets_css(target: &str, animation: &Animation, suffix: &str, rule: &str) -> String {
    let (keyframes, items): (Vec<String>, Vec<String>) = animation
        .parts
        .iter()
        .enumerate()
        .filter(|(_, part)| part.target == target)
        .filter_map(|(index, part)| part_css(index, part, animation.duration, suffix))
        .unzip();
    if items.is_empty() {
        return String::new();
    }
    format!(
        "{}{rule}{{animation:{}}}",
        keyframes.concat(),
        items.join(",")
    )
}

/// The whole stylesheet: origins, keyframes, rules, and the replay copies for hover and focus.
///
/// `master` gives `colour` parts the element's own paint.
#[must_use]
pub fn css(animation: &Animation, master: &str) -> String {
    if animation.uses_timeline() {
        return timeline_css(animation, master);
    }
    let mut base = String::new();
    let mut replay = String::new();
    // One rule per target: a second `animation:` rule for a selector would replace the first.
    for target in unique_targets(animation, |_| true) {
        base.push_str(&presets_css(target, animation, "", target));
        if !animation.replay.is_empty() {
            let selectors = replay_selectors(animation, target);
            replay.push_str(&presets_css(target, animation, "r", &selectors));
        }
    }
    format!(
        "@media (prefers-reduced-motion:no-preference){{{}{base}{replay}}}",
        origins(animation).concat()
    )
}

/// The rules inside the `no-preference` block, without the replay copies.
#[must_use]
pub fn motion_css(animation: &Animation, master: &str) -> String {
    let mut plain = animation.clone();
    plain.replay.clear();
    let sheet = css(&plain, master);
    let inner = sheet.split_once('{').map_or("", |(_, rest)| rest);
    inner.strip_suffix('}').unwrap_or(inner).to_owned()
}

/// The rules that show the chosen `still` frame; empty when the master is the still.
///
/// # Errors
///
/// When the stylesheet cannot be read back (it is always one `css` wrote, so this is not expected).
pub fn still_css(animation: &Animation, master: &str) -> Result<String, StillError> {
    let time = match animation.still {
        None => return Ok(String::new()),
        Some(Still::End(_)) => animation.duration,
        Some(Still::At(time)) => time,
    };
    still::static_rules(&motion_css(animation, master), time)
}

/// `<svg ...>` of the first svg tag: `<svg\b[^>]*>`, the `\b` as Python reads it.
fn svg_open(text: &str) -> Option<(usize, usize)> {
    let mut at = 0;
    while let Some(found) = text.get(at..).and_then(|rest| rest.find("<svg")) {
        let start = at + found;
        let name_end = start + "<svg".len();
        let boundary = text
            .get(name_end..)
            .and_then(|rest| rest.chars().next())
            .is_none_or(|c| !is_word(c));
        if boundary {
            let close = text.get(name_end..)?.find('>')?;
            return Some((start, name_end + close + 1));
        }
        at = name_end;
    }
    None
}

/// The master with what the draw presets need on its shapes.
#[must_use]
pub fn prepare(master: &str, animation: &Animation) -> String {
    let wanted: Vec<&str> = animation
        .parts
        .iter()
        .filter(|part| matches!(part.preset, Preset::DrawIn | Preset::DrawFill))
        .map(|part| part.target.as_str())
        .collect();
    let mut out = String::new();
    let mut done = 0;
    for tag in tags(master) {
        if !DRAWABLE.contains(&tag.name)
            || tag.attrs.contains("pathLength")
            || !wanted.iter().any(|selector| selects(tag.attrs, selector))
        {
            continue;
        }
        let end = tag.start + 1 + tag.name.len() + tag.attrs.len() + tag.close.len() + 1;
        out.push_str(master.get(done..tag.start).unwrap_or(""));
        let _ = write!(
            out,
            "<{}{} pathLength=\"1\"{}>",
            tag.name, tag.attrs, tag.close
        );
        done = end;
    }
    out.push_str(master.get(done..).unwrap_or(""));
    out
}

/// `svg` with a `<style>` as its first child.
#[must_use]
pub fn with_style(svg: &str, rules: &str) -> String {
    let Some((_, end)) = svg_open(svg) else {
        return svg.to_owned();
    };
    format!(
        "{}<style>{rules}</style>{}",
        svg.get(..end).unwrap_or(""),
        svg.get(end..).unwrap_or("")
    )
}

/// The animated SVG for a master. Deterministic; the master is not changed on disk.
///
/// # Errors
///
/// When the `still` frame cannot be computed (see [`still_css`]).
pub fn render(master: &str, animation: &Animation) -> Result<String, StillError> {
    let text = prepare(master, animation);
    let style = format!(
        "<style>{}{}</style>",
        still_css(animation, master)?,
        css(animation, master)
    );
    let Some((start, end)) = svg_open(&text) else {
        return Ok(text);
    };
    let mut tag = text.get(start..end).unwrap_or("").to_owned();
    if animation.replay.contains(&Replay::Focus) && !tag.contains("tabindex") {
        tag = format!("{} tabindex=\"0\">", tag.strip_suffix('>').unwrap_or(&tag));
    }
    Ok(format!(
        "{}{tag}{style}{}",
        text.get(..start).unwrap_or(""),
        text.get(end..).unwrap_or("")
    ))
}

/// True when every animation a reduce block starts changes only `opacity` (a fade or pulse, not motion).
fn opacity_only(block: &str, text: &str) -> bool {
    let (Some(names), Some(braced), Some(property)) =
        (ANIMATION_NAME.as_ref(), BRACED.as_ref(), PROPERTY.as_ref())
    else {
        return false;
    };
    let mut seen = false;
    let mut at = 0;
    while at <= block.len() {
        let Some(found) = names.captures_at(block, at) else {
            break;
        };
        let (Some(whole), Some(name)) = (found.get(0), found.name("name")) else {
            break;
        };
        if !not_after_name(block, whole.start()) {
            at = after(block, whole.start());
            continue;
        }
        at = whole.end();
        seen = true;
        let pattern = format!(
            r"@keyframes{SPACE}+{}{SPACE}*\{{(?P<body>(?:[^{{}}]|\{{[^{{}}]*\}})*)\}}",
            regex::escape(name.as_str())
        );
        let Some(body) = Regex::new(&pattern)
            .ok()
            .and_then(|pattern| pattern.captures(text))
            .and_then(|found| found.name("body").map(|body| body.as_str().to_owned()))
        else {
            return false;
        };
        let joined = braced
            .captures_iter(&body)
            .filter_map(|found| found.name("body").map(|inner| inner.as_str()))
            .collect::<Vec<_>>()
            .join(" ");
        let props: Vec<&str> = property
            .captures_iter(&joined)
            .filter_map(|found| found.name("prop").map(|prop| prop.as_str()))
            .collect();
        if props.is_empty() || props.iter().any(|prop| *prop != "opacity") {
            return false;
        }
    }
    seen
}

/// Byte offset one past the `}` that closes a block opened just before `from`, and the end of the block's content.
fn block_end(text: &str, from: usize) -> (usize, usize) {
    let mut depth = 1_u32;
    let mut end = from;
    for byte in text.bytes().skip(from) {
        if depth == 0 {
            break;
        }
        match byte {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => {}
        }
        end += 1;
    }
    // Python drops the last character of the block; an unclosed block loses its last character instead.
    let content_end = if depth == 0 {
        end - 1
    } else {
        text.char_indices().next_back().map_or(end, |(at, _)| at)
    };
    (end, content_end)
}

/// True when CSS animation is declared outside `prefers-reduced-motion: no-preference` (or a reduce reset).
#[must_use]
pub fn unguarded_animation(text: &str) -> bool {
    let (Some(blocks), Some(reset_pattern), Some(keyframes), Some(declared)) = (
        REDUCED_BLOCK.as_ref(),
        RESET.as_ref(),
        KEYFRAMES.as_ref(),
        ANIMATION.as_ref(),
    ) else {
        return false;
    };
    let mut rest = text.to_owned();
    let mut cancelled = false;
    while let Some(found) = blocks.captures(&rest) {
        let (Some(whole), Some(mode)) = (found.get(0), found.name("mode")) else {
            break;
        };
        let (end, content_end) = block_end(&rest, whole.end());
        let block = rest.get(whole.end()..content_end).unwrap_or("").to_owned();
        let is_reduce = mode.as_str() == "reduce";
        rest = format!(
            "{}{}",
            rest.get(..whole.start()).unwrap_or(""),
            rest.get(end..).unwrap_or("")
        );
        if is_reduce {
            if reset_pattern.is_match(&block) {
                cancelled = true;
            } else if !opacity_only(&block, text) {
                rest.push_str(&block);
            }
        }
    }
    let stripped = keyframes.replace_all(&rest, "");
    let guarded = search(declared, &stripped, |start| {
        not_after_name(&stripped, start)
    })
    .is_some();
    guarded && !cancelled
}

/// The small script that replays animated `<img>` marks on hover or focus (an `<img>` cannot be hovered inside).
#[must_use]
pub fn loader(defaults: &BTreeMap<String, Vec<String>>) -> String {
    let entries: Vec<String> = defaults
        .iter()
        .map(|(key, modes)| {
            let modes: Vec<String> = modes
                .iter()
                .map(|mode| crate::text::json_string(mode))
                .collect();
            format!("{}: [{}]", crate::text::json_string(key), modes.join(", "))
        })
        .collect();
    let defaults = format!("{{{}}}", entries.join(", "));
    [
        "/* Replays brand animations shown with <img data-brandforge-anim=\"id\">. Does nothing under reduced motion. */\n",
        "(function () {\n",
        "  \"use strict\";\n",
        &format!("  var DEFAULTS = {defaults};\n"),
        "  var reduce = window.matchMedia && window.matchMedia(\"(prefers-reduced-motion: reduce)\");\n",
        "  function init(img) {\n",
        "    if (reduce && reduce.matches) { return; }\n",
        "    var attr = img.getAttribute(\"data-brandforge-replay\");\n",
        "    var modes = attr !== null ? attr.split(/\\s+/) : (DEFAULTS[img.getAttribute(\"data-brandforge-anim\")] || []);\n",
        "    var base = (img.getAttribute(\"src\") || \"\").split(\"?\")[0];\n",
        "    var count = 0;\n",
        "    function replay() { count += 1; img.setAttribute(\"src\", base + \"?r=\" + count); }\n",
        "    if (modes.indexOf(\"hover\") >= 0) { img.addEventListener(\"pointerenter\", replay); }\n",
        "    if (modes.indexOf(\"focus\") >= 0) {\n",
        "      if (!img.hasAttribute(\"tabindex\")) { img.tabIndex = 0; }\n",
        "      img.addEventListener(\"focus\", replay);\n",
        "    }\n",
        "  }\n",
        "  function start() {\n",
        "    Array.prototype.forEach.call(document.querySelectorAll(\"img[data-brandforge-anim]\"), init);\n",
        "  }\n",
        "  if (document.readyState === \"loading\") { document.addEventListener(\"DOMContentLoaded\", start); }\n",
        "  else { start(); }\n",
        "})();\n",
    ]
    .concat()
}
