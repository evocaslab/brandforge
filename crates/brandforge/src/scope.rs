//! Scope a stylesheet under one root class, so it can sit inside another document without leaking.
//!
//! Port of `src/brandforge/scope.py`. Only the CSS this package writes goes through here (plain rules, `@media`,
//! `@keyframes`), so the parser is small: it splits blocks by brace depth and selector lists by top-level commas.

use std::fmt::Write as _;
use std::sync::LazyLock;

use regex::Regex;

use crate::text::strip;

static ROOT_STATE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?s)^(:root(?:\[[^\]]*\]|:not\((?:\[[^\]]*\])\))*)\s*(.*)$").ok()
});
static COMMENT: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?s)/\*.*?\*/").ok());

const AT_NESTED: [&str; 2] = ["@media", "@supports"];

/// `text` split at every top-level `sep` (not inside `()` or `[]`).
fn split_top(text: &str, sep: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0_i32;
    let mut start = 0;
    for (index, ch) in text.char_indices() {
        if ch == '(' || ch == '[' {
            depth += 1;
        } else if ch == ')' || ch == ']' {
            depth -= 1;
        } else if ch == sep && depth == 0 {
            parts.push(&text[start..index]);
            start = index + ch.len_utf8();
        }
    }
    parts.push(&text[start..]);
    parts
}

/// Top-level `(prelude, body)` pairs of a stylesheet.
fn blocks(css: &str) -> Vec<(&str, &str)> {
    let mut out = Vec::new();
    let mut depth = 0_i32;
    let mut prelude_start = 0;
    let mut body_start = 0;
    let mut prelude = "";
    for (index, ch) in css.char_indices() {
        if ch == '{' {
            if depth == 0 {
                prelude = strip(&css[prelude_start..index]);
                body_start = index + 1;
            }
            depth += 1;
        } else if ch == '}' {
            depth -= 1;
            if depth == 0 {
                out.push((prelude, &css[body_start..index]));
                prelude_start = index + 1;
            }
        }
    }
    out
}

fn selector(selector: &str, root: &str) -> String {
    let sel = strip(selector);
    if sel.is_empty() {
        return String::new();
    }
    if let Some(state) = ROOT_STATE.as_ref().and_then(|re| re.captures(sel)) {
        // A host-state condition (theme attribute) in front of the brand root.
        let joined = format!("{} {root} {}", &state[1], &state[2]);
        return joined.trim_end().to_owned();
    }
    if sel == "html" || sel == "body" {
        return root.to_owned();
    }
    if sel.starts_with("html ") || sel.starts_with("body ") {
        let rest = sel.split_once(' ').map_or("", |(_, rest)| rest);
        return format!("{root} {rest}");
    }
    format!("{root} {sel}")
}

/// Every selector of `css` is prefixed with `root`; at-rules keep their shape.
#[must_use]
pub fn scope_css(css: &str, root: &str) -> String {
    let mut out = String::new();
    for (prelude, body) in blocks(css) {
        if AT_NESTED.iter().any(|at| prelude.starts_with(at)) {
            let _ = write!(out, "{prelude}{{{}}}", scope_css(body, root));
        } else if prelude.starts_with('@') {
            let _ = write!(out, "{prelude}{{{body}}}");
        } else {
            let selectors: Vec<String> = split_top(prelude, ',')
                .into_iter()
                .map(|part| selector(part, root))
                .collect();
            let _ = write!(out, "{}{{{body}}}", selectors.join(","));
        }
    }
    out
}

/// `css` without its `/* ... */` comments.
#[must_use]
pub fn strip_comments(css: &str) -> String {
    match COMMENT.as_ref() {
        Some(re) => re.replace_all(css, "").into_owned(),
        None => css.to_owned(),
    }
}
