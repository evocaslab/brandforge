//! Text rules for the identity lines (`tagline`, `mission`, `vision`), per language. All are warnings, so
//! `check --strict` fails on them.

use crate::model::{Brand, Localized};
use crate::text::casefold;

const TAGLINE_MAX_WORDS: usize = 8;
const MISSION_MAX_WORDS: usize = 35;

/// One broken rule: the finding code, the field with its language (`mission.en`) and the message.
pub(crate) struct Problem {
    pub code: &'static str,
    pub place: String,
    pub message: String,
}

/// Words of a text; a lone dash or other punctuation is not a word.
fn words(text: &str) -> usize {
    text.split_whitespace()
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .count()
}

/// Sentences of a text. A new one starts after `.`, `!`, `?` or `…` and a space, at an upper-case letter, so
/// `e.g. a tool` and `2.0` stay in one sentence.
fn sentences(text: &str) -> usize {
    let mut ended = false;
    let mut count = 1;
    for word in text.split_whitespace() {
        if ended
            && word
                .chars()
                .find(|c| c.is_alphanumeric())
                .is_some_and(char::is_uppercase)
        {
            count += 1;
        }
        ended = word
            .trim_end_matches(['"', '\'', ')', '»', '”'])
            .ends_with(['.', '!', '?', '…']);
    }
    count
}

/// The comparable form of a line: case and closing punctuation do not make it another text.
fn plain(text: &str) -> String {
    casefold(text.trim().trim_end_matches(['.', '!', '?', '…']))
}

fn each<'a>(field: &'a str, text: &'a Localized) -> impl Iterator<Item = (String, &'a str)> {
    text.iter()
        .map(move |(code, line)| (format!("{field}.{code}"), line.as_str()))
}

pub(crate) fn problems(brand: &Brand) -> Vec<Problem> {
    let mut out = Vec::new();
    let mut add = |code, place: &str, message: String| {
        out.push(Problem {
            code,
            place: place.to_owned(),
            message,
        });
    };
    for (place, line) in each("tagline", &brand.tagline) {
        let count = words(line);
        if count > TAGLINE_MAX_WORDS {
            add(
                "tagline-too-long",
                &place,
                format!("{place}: {count} words, at most {TAGLINE_MAX_WORDS}"),
            );
        }
    }
    for (code, line) in &brand.tagline {
        let same = brand
            .description
            .as_ref()
            .and_then(|d| d.get(code))
            .is_some_and(|d| plain(d) == plain(line));
        if same {
            let place = format!("tagline.{code}");
            add(
                "tagline-repeats-description",
                &place,
                format!("{place}: the same text as description.{code}"),
            );
        }
    }
    for (field, text, code) in [
        ("mission", &brand.mission, "mission-sentences"),
        ("vision", &brand.vision, "vision-sentences"),
    ] {
        for (place, line) in each(field, text) {
            let count = sentences(line);
            if count > 1 {
                add(
                    code,
                    &place,
                    format!("{place}: {count} sentences, one is enough"),
                );
            }
        }
    }
    for (place, line) in each("mission", &brand.mission) {
        let count = words(line);
        if count > MISSION_MAX_WORDS {
            add(
                "mission-too-long",
                &place,
                format!("{place}: {count} words, at most {MISSION_MAX_WORDS}"),
            );
        }
    }
    out
}
