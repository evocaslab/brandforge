//! `@media (prefers-color-scheme: ..)` blocks of a master.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;

use super::recolour;

static SCHEME: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"@media\s*\(\s*prefers-color-scheme\s*:\s*(dark|light)\s*\)\s*\{").ok()
});

/// One piece of an SVG text: outside any scheme block, or one block.
#[derive(Debug)]
pub enum Piece<'t> {
    Plain(&'t str),
    Block {
        dark: bool,
        /// The whole rule, `@media` to the closing brace.
        whole: &'t str,
        /// What the braces hold.
        body: &'t str,
    },
}

/// The text cut at its scheme blocks, in order. A block that never closes stays plain text.
#[must_use]
pub fn scheme_pieces(svg: &str) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    let mut rest = svg;
    if let Some(scheme) = SCHEME.as_ref() {
        while let Some(found) = scheme.captures(rest) {
            let (Some(open), Some(name)) = (found.get(0), found.get(1)) else {
                break;
            };
            let body = &rest[open.end()..];
            let mut depth = 1_u32;
            let close = body.char_indices().find(|&(_, ch)| {
                match ch {
                    '{' => depth += 1,
                    '}' => depth -= 1,
                    _ => {}
                }
                depth == 0
            });
            let Some((end, _)) = close else {
                break;
            };
            let after = open.end() + end + 1;
            pieces.push(Piece::Plain(&rest[..open.start()]));
            pieces.push(Piece::Block {
                dark: name.as_str() == "dark",
                whole: &rest[open.start()..after],
                body: &body[..end],
            });
            rest = &rest[after..];
        }
    }
    pieces.push(Piece::Plain(rest));
    pieces
}

/// The dark variant of a light master: its colours go through `mapping`, except in its own dark blocks. Those are the
/// author's dark colours already, so the block stays as written (a dark value that is also some role's light value
/// must not be mapped a second time).
#[must_use]
pub fn dark_recolour(text: &str, mapping: &BTreeMap<String, String>) -> String {
    let unmapped = BTreeMap::new();
    scheme_pieces(text)
        .into_iter()
        .map(|piece| match piece {
            Piece::Plain(plain) => recolour(plain, mapping),
            Piece::Block {
                dark: true, whole, ..
            } => recolour(whole, &unmapped),
            Piece::Block { whole, .. } => recolour(whole, mapping),
        })
        .collect()
}
