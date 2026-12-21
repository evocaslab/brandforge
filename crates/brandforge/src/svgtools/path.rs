//! Points of a path `d` string. The floating-point operations keep Python's order, so the results match to the bit.

use std::fmt;
use std::sync::LazyLock;

use regex::Regex;

use super::xml::{NUMBER, float};
use crate::text::{py_float, py_repr};

type Point = (f64, f64);

static TOKENS: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(&format!("[MmLlHhVvCcSsQqTtAaZz]|{NUMBER}")).ok());

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathError {
    StartsWithNumber,
    /// A command letter where a number belongs.
    NotANumber(String),
    TooFewNumbers(char),
    /// An arc with an infinite rotation (`math.cos` refuses it).
    NotFinite(String),
    /// A number after `Z`, where no command takes it (Python failed with an `IndexError`).
    NumberAfterClose,
}

impl fmt::Display for PathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StartsWithNumber => f.write_str("path data starts with a number"),
            Self::NotANumber(token) => {
                write!(f, "could not convert string to float: {}", py_repr(token))
            }
            Self::TooFewNumbers(command) => write!(
                f,
                "path command {} has too few numbers",
                py_repr(&command.to_string())
            ),
            Self::NotFinite(value) => write!(f, "expected a finite input, got {value}"),
            Self::NumberAfterClose => f.write_str("path data has numbers no command takes"),
        }
    }
}

impl std::error::Error for PathError {}

fn bezier(control: &[Point]) -> impl Iterator<Item = Point> {
    const STEPS: u32 = 24;
    (0..=STEPS).map(move |i| {
        let t = f64::from(i) / f64::from(STEPS);
        let mut points = control.to_vec();
        while points.len() > 1 {
            points = points
                .windows(2)
                .map(|pair| {
                    let (a, b) = (pair[0], pair[1]);
                    ((1.0 - t) * a.0 + t * b.0, (1.0 - t) * a.1 + t * b.1)
                })
                .collect();
        }
        points.first().copied().unwrap_or_default()
    })
}

fn angle(ux: f64, uy: f64, vx: f64, vy: f64) -> f64 {
    (ux * vy - uy * vx).atan2(ux * vx + uy * vy)
}

/// Points along an SVG elliptical arc (endpoint to centre parameterisation, SVG 1.1 appendix F.6).
#[allow(
    clippy::float_cmp,
    reason = "Python compares exactly: a zero radius or the same end"
)]
fn arc(
    start: Point,
    (rx, ry): (f64, f64),
    rotation: f64,
    large: bool,
    sweep: bool,
    end: Point,
) -> Result<Vec<Point>, PathError> {
    const STEPS: u32 = 48;
    if rx == 0.0 || ry == 0.0 || start == end {
        return Ok(vec![start, end]);
    }
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    let phi = rotation.to_radians();
    if phi.is_infinite() {
        return Err(PathError::NotFinite(py_float(phi)));
    }
    let (cos_p, sin_p) = (phi.cos(), phi.sin());
    let (dx, dy) = ((start.0 - end.0) / 2.0, (start.1 - end.1) / 2.0);
    let x1 = cos_p * dx + sin_p * dy;
    let y1 = -sin_p * dx + cos_p * dy;
    let lambda = x1 * x1 / (rx * rx) + y1 * y1 / (ry * ry);
    if lambda > 1.0 {
        (rx, ry) = (rx * lambda.sqrt(), ry * lambda.sqrt());
    }
    let numerator = (rx * rx) * (ry * ry) - (rx * rx) * (y1 * y1) - (ry * ry) * (x1 * x1);
    let denominator = (rx * rx) * (y1 * y1) + (ry * ry) * (x1 * x1);
    let sign = if large == sweep { -1.0 } else { 1.0 };
    let coefficient = 0.0_f64.max(numerator / denominator).sqrt() * sign;
    let (cxp, cyp) = (coefficient * rx * y1 / ry, -coefficient * ry * x1 / rx);
    let cx = cos_p * cxp - sin_p * cyp + f64::midpoint(start.0, end.0);
    let cy = sin_p * cxp + cos_p * cyp + f64::midpoint(start.1, end.1);

    let theta = angle(1.0, 0.0, (x1 - cxp) / rx, (y1 - cyp) / ry);
    let mut delta = angle(
        (x1 - cxp) / rx,
        (y1 - cyp) / ry,
        (-x1 - cxp) / rx,
        (-y1 - cyp) / ry,
    );
    let turn = 2.0 * std::f64::consts::PI;
    if !sweep && delta > 0.0 {
        delta -= turn;
    } else if sweep && delta < 0.0 {
        delta += turn;
    }
    Ok((0..=STEPS)
        .map(|i| {
            let a = theta + delta * f64::from(i) / f64::from(STEPS);
            let (px, py) = (rx * a.cos(), ry * a.sin());
            (cos_p * px - sin_p * py + cx, sin_p * px + cos_p * py + cy)
        })
        .collect())
}

const fn argument_count(command: char) -> usize {
    match command {
        'h' | 'v' => 1,
        'm' | 'l' | 't' => 2,
        's' | 'q' => 4,
        'c' => 6,
        'a' => 7,
        _ => 0,
    }
}

fn is_command(token: &str) -> bool {
    token.chars().all(|c| c.is_ascii_alphabetic())
}

/// The tokens of `data`. An arc's two flags are one character each, so `a1 1 0 011 1` reads `0 1 1 1` after the
/// rotation (SVG 1.1 grammar: no separator is needed after a flag).
fn tokenize(data: &str) -> Vec<&str> {
    let Some(regex) = TOKENS.as_ref() else {
        return Vec::new();
    };
    let mut tokens = Vec::new();
    let (mut at, mut arc_index) = (0, None::<usize>);
    while let Some(found) = regex.find_at(data, at) {
        let token = found.as_str();
        at = found.end();
        if is_command(token) {
            arc_index = matches!(token, "A" | "a").then_some(0);
            tokens.push(token);
            continue;
        }
        let Some(index) = arc_index else {
            tokens.push(token);
            continue;
        };
        let flag = index % 7 == 3 || index % 7 == 4;
        arc_index = Some(index + 1);
        if flag && token.len() > 1 && (token.starts_with('0') || token.starts_with('1')) {
            tokens.push(&data[found.start()..=found.start()]);
            at = found.start() + 1;
        } else {
            tokens.push(token);
        }
    }
    tokens
}

/// The numbers the command `letter` takes from the tokens at `at`.
fn arguments(tokens: &[&str], at: usize, letter: char) -> Result<Vec<f64>, PathError> {
    let count = argument_count(letter.to_ascii_lowercase());
    let args = tokens[at..tokens.len().min(at + count)]
        .iter()
        .map(|&t| float(t).ok_or_else(|| PathError::NotANumber(t.to_owned())))
        .collect::<Result<Vec<f64>, _>>()?;
    if args.len() < count {
        return Err(PathError::TooFewNumbers(letter));
    }
    Ok(args)
}

/// Vertices and curve samples of a path `d` string.
///
/// # Errors
///
/// Malformed data.
pub fn path_points(data: &str) -> Result<Vec<(f64, f64)>, PathError> {
    let tokens = tokenize(data);
    let mut points: Vec<Point> = Vec::new();
    let (mut current, mut start) = ((0.0, 0.0), (0.0, 0.0));
    let mut previous_control: Option<Point> = None;
    let mut previous = ' ';
    let mut at = 0;
    let mut command: Option<char> = None;
    while let Some(&token) = tokens.get(at) {
        if is_command(token) {
            command = token.chars().next();
            at += 1;
            if matches!(command, Some('Z' | 'z')) {
                current = start;
                points.push(current);
                (previous_control, previous) = (None, 'z');
                continue;
            }
        }
        let Some(letter) = command else {
            return Err(PathError::StartsWithNumber);
        };
        let low = letter.to_ascii_lowercase();
        let args = arguments(&tokens, at, letter)?;
        at += args.len();
        let relative = letter.is_ascii_lowercase();
        let (ox, oy) = if relative { current } else { (0.0, 0.0) };
        let arg = |i: usize| args.get(i).copied().unwrap_or_default();
        let pair = |i: usize| (arg(i) + ox, arg(i + 1) + oy);
        // The previous control point mirrored, after a command of the same family.
        let mirrored = |family: [char; 2]| {
            previous_control
                .filter(|_| family.contains(&previous))
                .map_or(current, |control| {
                    (2.0 * current.0 - control.0, 2.0 * current.1 - control.1)
                })
        };
        let mut control = None;
        match low {
            'm' => {
                current = pair(0);
                start = current;
                points.push(current);
                command = Some(if relative { 'l' } else { 'L' });
            }
            'l' => {
                current = pair(0);
                points.push(current);
            }
            'h' => {
                current = (arg(0) + ox, current.1);
                points.push(current);
            }
            'v' => {
                current = (current.0, arg(0) + oy);
                points.push(current);
            }
            'c' => {
                let (p1, p2, end) = (pair(0), pair(2), pair(4));
                points.extend(bezier(&[current, p1, p2, end]));
                (current, control) = (end, Some(p2));
            }
            's' => {
                let p1 = mirrored(['c', 's']);
                let (p2, end) = (pair(0), pair(2));
                points.extend(bezier(&[current, p1, p2, end]));
                (current, control) = (end, Some(p2));
            }
            'q' => {
                let (p1, end) = (pair(0), pair(2));
                points.extend(bezier(&[current, p1, end]));
                (current, control) = (end, Some(p1));
            }
            't' => {
                let p1 = mirrored(['q', 't']);
                let end = pair(0);
                points.extend(bezier(&[current, p1, end]));
                (current, control) = (end, Some(p1));
            }
            'a' => {
                let end = pair(5);
                points.extend(arc(
                    current,
                    (arg(0), arg(1)),
                    arg(2),
                    arg(3) != 0.0,
                    arg(4) != 0.0,
                    end,
                )?);
                current = end;
            }
            _ => return Err(PathError::NumberAfterClose),
        }
        (previous_control, previous) = (control, low);
    }
    Ok(points)
}
