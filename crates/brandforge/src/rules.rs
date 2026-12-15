//! The rules the schema cannot say: the validators and cross-field checks of `src/brandforge/config.py`, with the
//! Python tool's wording and order, so a refused kit reads the same from both.

use std::collections::{BTreeMap, BTreeSet};

use crate::model::{
    AnimPart, Animation, Asset, Brand, CommentBody, DevItem, DevStatus, Localized, Preset, Still,
    VOICE_EXPORTS,
};
use crate::text::{casefold, py_list, py_repr, short_number};

const HEX_LEN: usize = 7;

fn is_hex(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == HEX_LEN
        && bytes.starts_with(b"#")
        && bytes.iter().skip(1).all(u8::is_ascii_hexdigit)
}

/// One refused field of a part of the kit: where it is (dotted path) and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldProblem {
    pub place: String,
    pub message: String,
}

fn keys_problem(place: &str, text: &Localized, codes: &BTreeSet<&str>) -> Option<String> {
    let keys: BTreeSet<&str> = text.keys().map(String::as_str).collect();
    (keys != *codes).then(|| {
        format!(
            "{place}: keys {} must equal languages {}",
            py_list(keys.iter().copied()),
            py_list(codes.iter().copied())
        )
    })
}

/// A font path (below the family directory it is inherited from) stays inside the kit.
fn path_stays_inside(path: &str, family_dirs: &[String]) -> bool {
    let posix = path.replace('\\', "/");
    let rel = family_dirs
        .iter()
        .find_map(|dir| posix.strip_prefix(dir.as_str())?.strip_prefix('/'))
        .unwrap_or(&posix);
    let first = rel.split('/').next().unwrap_or_default();
    !(path.starts_with(['/', '\\']) || rel.split('/').any(|p| p == "..") || first.contains(':'))
}

fn preset_name(preset: Preset) -> &'static str {
    match preset {
        Preset::DrawIn => "draw-in",
        Preset::DrawFill => "draw-fill",
        Preset::Fade => "fade",
        Preset::FadeOut => "fade-out",
        Preset::Slide => "slide",
        Preset::Colour => "colour",
        Preset::SettleRotate => "settle-rotate",
        Preset::Spin => "spin",
        Preset::Pulse => "pulse",
    }
}

/// Extra fields each preset accepts besides target, start and duration.
const fn preset_fields(preset: Preset) -> &'static [&'static str] {
    match preset {
        Preset::DrawIn | Preset::DrawFill => &["ease"],
        Preset::Fade | Preset::FadeOut => &["ease", "opacity", "back"],
        Preset::Slide => &["ease", "from_offset", "to_offset", "back"],
        Preset::Colour => &["ease", "from_colour", "to_colour", "back"],
        Preset::SettleRotate => &["ease", "from_angle", "origin"],
        Preset::Spin => &["direction", "speed", "spin_up", "settle", "end", "origin"],
        Preset::Pulse => &["count", "scale", "origin"],
    }
}

/// The property a preset drives on the shared per-target timeline; `None`: it cannot share one or loop.
const fn timeline_channel(preset: Preset) -> Option<&'static str> {
    match preset {
        Preset::Fade | Preset::FadeOut => Some("opacity"),
        Preset::Slide => Some("translate"),
        Preset::Colour => Some("paint"),
        Preset::DrawIn | Preset::DrawFill | Preset::SettleRotate | Preset::Spin | Preset::Pulse => {
            None
        }
    }
}

fn part_problem(part: &AnimPart) -> Option<String> {
    let given = [
        ("ease", part.ease.is_some()),
        ("from_angle", part.from_angle.is_some()),
        ("origin", part.origin.is_some()),
        ("direction", part.direction.is_some()),
        ("speed", part.speed.is_some()),
        ("spin_up", part.spin_up.is_some()),
        ("settle", part.settle.is_some()),
        ("end", part.end.is_some()),
        ("count", part.count.is_some()),
        ("scale", part.scale.is_some()),
        ("from_offset", part.from_offset.is_some()),
        ("to_offset", part.to_offset.is_some()),
        ("opacity", part.opacity.is_some()),
        ("from_colour", part.from_colour.is_some()),
        ("to_colour", part.to_colour.is_some()),
        ("back", part.back.is_some()),
    ];
    let allowed = preset_fields(part.preset);
    let extra: Vec<&str> = given
        .iter()
        .filter(|(name, set)| *set && !allowed.contains(name))
        .map(|&(name, _)| name)
        .collect();
    if !extra.is_empty() {
        return Some(format!(
            "preset {} does not take {}",
            py_repr(preset_name(part.preset)),
            extra.join(", ")
        ));
    }
    let needs = match part.preset {
        Preset::Spin if part.speed.is_none() => "`speed` (turns per second)",
        Preset::Slide if part.from_offset.is_none() && part.to_offset.is_none() => {
            "`from_offset` or `to_offset`"
        }
        Preset::Colour if part.from_colour.is_none() && part.to_colour.is_none() => {
            "`from_colour` or `to_colour`"
        }
        _ => return None,
    };
    Some(format!(
        "preset {} needs {needs}",
        py_repr(preset_name(part.preset))
    ))
}

fn loop_problem(animation: &Animation) -> Option<String> {
    if !animation.repeat {
        return None;
    }
    if !animation.replay.is_empty() {
        return Some("a looping animation takes no `replay`".to_owned());
    }
    let part = animation
        .parts
        .iter()
        .find(|part| timeline_channel(part.preset).is_none())?;
    Some(format!(
        "part {}: preset {} cannot be in a loop (use fade, fade-out, slide, colour)",
        part.target,
        py_repr(preset_name(part.preset))
    ))
}

fn overlap_problem(animation: &Animation) -> Option<String> {
    let uses_timeline = animation.repeat
        || animation.parts.iter().any(|part| {
            matches!(
                part.preset,
                Preset::FadeOut | Preset::Slide | Preset::Colour
            ) || part.opacity.is_some()
                || part.back.is_some()
        });
    if !uses_timeline {
        return None;
    }
    let mut parts: Vec<&AnimPart> = animation.parts.iter().collect();
    parts.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut busy: BTreeMap<(&str, &str), f64> = BTreeMap::new();
    for part in parts {
        let Some(channel) = timeline_channel(part.preset) else {
            continue;
        };
        let key = (part.target.as_str(), channel);
        if part.start < busy.get(&key).copied().unwrap_or(0.0) - 1e-9 {
            return Some(format!(
                "part {}: two {channel} parts overlap in time (give each a `duration`)",
                part.target
            ));
        }
        let end = part.duration.map_or(animation.duration, |d| part.start + d);
        busy.insert(key, end);
    }
    None
}

fn still_problem(animation: &Animation) -> Option<String> {
    let Some(Still::At(time)) = animation.still else {
        return None;
    };
    (time > animation.duration).then(|| {
        format!(
            "still: {} s is over the total {} s",
            short_number(time),
            short_number(animation.duration)
        )
    })
}

fn fit_problem(animation: &Animation) -> Option<String> {
    let total = animation.duration;
    animation.parts.iter().find_map(|part| {
        let end = part.duration.map(|d| part.start + d);
        if let Some(end) = end.filter(|&end| end > total + 1e-9) {
            Some(format!(
                "part {}: start + duration ({} s) is over the total {} s",
                part.target,
                short_number(end),
                short_number(total)
            ))
        } else if part.start >= total {
            Some(format!(
                "part {}: start {} s is not before the total {} s",
                part.target,
                short_number(part.start),
                short_number(total)
            ))
        } else {
            None
        }
    })
}

fn animation_problems(index: usize, asset: &Asset, out: &mut Vec<FieldProblem>) {
    let Some(animation) = &asset.animation else {
        return;
    };
    let before = out.len();
    out.extend(
        animation
            .parts
            .iter()
            .enumerate()
            .filter_map(|(number, part)| {
                part_problem(part).map(|message| FieldProblem {
                    place: format!("assets.{index}.animation.parts.{number}"),
                    message,
                })
            }),
    );
    if out.len() > before {
        return;
    }
    let message = loop_problem(animation)
        .or_else(|| overlap_problem(animation))
        .or_else(|| still_problem(animation))
        .or_else(|| fit_problem(animation));
    if let Some(message) = message {
        out.push(FieldProblem {
            place: format!("assets.{index}.animation"),
            message,
        });
    }
}

/// Problems of single parts of the kit (the model validators of the Python types). When there are any, the
/// cross-field rules are not run, as in Python.
#[must_use]
pub fn field_problems(brand: &Brand) -> Vec<FieldProblem> {
    let mut out = Vec::new();
    for (key, font) in &brand.fonts {
        for (number, file) in font.files.iter().enumerate() {
            if !path_stays_inside(&file.path, &brand.family_dirs) {
                out.push(FieldProblem {
                    place: format!("fonts.{key}.files.{number}"),
                    message: format!(
                        "font path {} must be relative to the kit and stay inside it",
                        py_repr(&file.path)
                    ),
                });
            }
        }
    }
    for (index, asset) in brand.assets.iter().enumerate() {
        animation_problems(index, asset, &mut out);
    }
    let items = brand.development.iter().flat_map(|d| d.items.iter());
    for (index, item) in items.enumerate() {
        for (number, variant) in item.variants.iter().enumerate() {
            let sources: Vec<&str> = [
                ("path", variant.path.is_some()),
                ("colours", variant.colours.is_some()),
                ("text", variant.text.is_some()),
            ]
            .iter()
            .filter(|(_, set)| *set)
            .map(|&(name, _)| name)
            .collect();
            let message = if sources.len() != 1 {
                let has = if sources.is_empty() {
                    "none".to_owned()
                } else {
                    py_list(sources.iter().copied())
                };
                Some(format!(
                    "variant {} needs exactly one of path, colours, text (has {has})",
                    py_repr(&variant.id)
                ))
            } else if variant
                .colours
                .as_ref()
                .is_some_and(indexmap::IndexMap::is_empty)
            {
                Some(format!(
                    "variant {}: colours must not be empty",
                    py_repr(&variant.id)
                ))
            } else {
                None
            };
            if let Some(message) = message {
                out.push(FieldProblem {
                    place: format!("development.items.{index}.variants.{number}"),
                    message,
                });
            }
        }
    }
    out
}

/// A brand without `extends:` lists 3-5 values; a product kit lists 1-5 of its own.
const MIN_OWN_VALUES: usize = 3;

/// Cross-field problems, one line each; empty when consistent.
#[must_use]
pub fn cross_field_problems(brand: &Brand) -> Vec<String> {
    let codes: BTreeSet<&str> = brand.languages.iter().map(|l| l.code.as_str()).collect();
    let mut out = Vec::new();
    if codes.len() != brand.languages.len() {
        out.push("languages: duplicate code".to_owned());
    }
    if !codes.contains(brand.default_language.as_str()) {
        out.push(format!(
            "default_language {} is not in languages",
            py_repr(&brand.default_language)
        ));
    }
    if let Some(values) = brand
        .values
        .as_ref()
        .filter(|v| brand.extends.is_none() && v.len() < MIN_OWN_VALUES)
    {
        out.push(format!(
            "values: {} item(s); a brand without `extends:` lists 3-5 (a product kit lists 1-5 of its own)",
            values.len()
        ));
    }
    text_problems(brand, &codes, &mut out);
    book_problems(brand, &codes, &mut out);
    legal_problems(brand, &codes, &mut out);
    voice_problems(brand, &codes, &mut out);
    development_problems(brand, &codes, &mut out);
    reference_problems(brand, &mut out);
    export_problems(brand, &mut out);
    out
}

fn text_problems(brand: &Brand, codes: &BTreeSet<&str>, out: &mut Vec<String>) {
    let mut texts: Vec<(String, &Localized)> = vec![
        ("name".into(), &brand.name),
        ("tagline".into(), &brand.tagline),
        ("mission".into(), &brand.mission),
        ("vision".into(), &brand.vision),
    ];
    for (key, role) in &brand.roles {
        if let Some(text) = &role.meaning {
            texts.push((format!("roles.{key}.meaning"), text));
        }
    }
    for asset in &brand.assets {
        if let Some(text) = &asset.label {
            texts.push((format!("assets.{}.label", asset.id), text));
        }
    }
    for asset in &brand.assets {
        if let Some(text) = &asset.note {
            texts.push((format!("assets.{}.note", asset.id), text));
        }
    }
    for (i, value) in brand.values.iter().flatten().enumerate() {
        texts.push((format!("values[{i}].word"), &value.word));
        texts.push((format!("values[{i}].line"), &value.line));
        texts.push((format!("values[{i}].behaviour"), &value.behaviour));
        if let Some(costs) = &value.costs {
            texts.push((format!("values[{i}].costs"), costs));
        }
    }
    out.extend(
        texts
            .iter()
            .filter_map(|(place, text)| keys_problem(place, text, codes)),
    );
}

fn book_problems(brand: &Brand, codes: &BTreeSet<&str>, out: &mut Vec<String>) {
    let book = &brand.book;
    let mut texts: Vec<(String, &Localized)> = Vec::new();
    if let Some(text) = &book.story {
        texts.push(("book.story".into(), text));
    }
    for (i, cand) in book.candidates.iter().enumerate() {
        if let Some(text) = &cand.note {
            texts.push((format!("book.candidates[{i}].note"), text));
        }
    }
    if let Some(usage) = &book.usage {
        if let Some(text) = usage.clear_space.as_ref().and_then(|c| c.note.as_ref()) {
            texts.push(("book.usage.clear_space.note".into(), text));
        }
        for (i, size) in usage.min_sizes.iter().enumerate() {
            if let Some(text) = &size.note {
                texts.push((format!("book.usage.min_sizes[{i}].note"), text));
            }
        }
        for (i, rule) in usage.rules.iter().enumerate() {
            texts.push((format!("book.usage.rules[{i}].text"), &rule.text));
        }
    }
    for (i, download) in book.downloads.iter().enumerate() {
        texts.push((format!("book.downloads[{i}].label"), &download.label));
    }
    for section in &book.sections {
        texts.push((
            format!("book.sections.{}.title", section.id),
            &section.title,
        ));
    }
    out.extend(
        texts
            .iter()
            .filter_map(|(place, text)| keys_problem(place, text, codes)),
    );
    book_references(brand, out);
    for section in &book.sections {
        let place = format!("book.sections.{}.files", section.id);
        if !section.files.contains_key(&brand.default_language) {
            out.push(format!("{place}: needs the default language"));
        }
        for code in section.files.keys().filter(|c| !codes.contains(c.as_str())) {
            out.push(format!("{place}: {} is not in languages", py_repr(code)));
        }
    }
    let ids: BTreeSet<&str> = book.sections.iter().map(|s| s.id.as_str()).collect();
    if ids.len() != book.sections.len() {
        out.push("book.sections: duplicate id".to_owned());
    }
}

fn book_references(brand: &Brand, out: &mut Vec<String>) {
    let Some(usage) = &brand.book.usage else {
        return;
    };
    let known: BTreeSet<&str> = brand.assets.iter().map(|a| a.id.as_str()).collect();
    let mut refs: Vec<(&str, &str)> = Vec::new();
    if let Some(c) = &usage.clear_space {
        refs.push(("book.usage.clear_space.asset", &c.asset));
    }
    refs.extend(
        usage
            .min_sizes
            .iter()
            .map(|m| ("book.usage.min_sizes.asset", m.asset.as_str())),
    );
    refs.extend(
        usage
            .rules
            .iter()
            .map(|r| ("book.usage.rules.asset", r.asset.as_str())),
    );
    for (place, id) in refs {
        if !known.contains(id) {
            out.push(format!("{place}: unknown asset {}", py_repr(id)));
        }
    }
    for rule in &usage.rules {
        if let Some(bg) = rule
            .background
            .as_deref()
            .filter(|bg| !brand.roles.contains_key(*bg))
        {
            out.push(format!(
                "book.usage.rules.background: unknown role {}",
                py_repr(bg)
            ));
        }
    }
}

fn legal_problems(brand: &Brand, codes: &BTreeSet<&str>, out: &mut Vec<String>) {
    let Some(legal) = &brand.legal else {
        return;
    };
    if let Some(text) = &legal.trademark {
        out.extend(keys_problem("legal.trademark", text, codes));
    }
    for id in legal.assets.keys() {
        if !brand.assets.iter().any(|a| a.id == *id) {
            out.push(format!("legal.assets: unknown asset {}", py_repr(id)));
        }
    }
}

fn voice_problems(brand: &Brand, codes: &BTreeSet<&str>, out: &mut Vec<String>) {
    let Some(voice) = &brand.voice else {
        return;
    };
    let mut texts: Vec<(String, &Localized)> = Vec::new();
    for (i, entry) in voice.personality.iter().enumerate() {
        texts.push((format!("voice.personality[{i}].is"), &entry.is_));
        texts.push((format!("voice.personality[{i}].not"), &entry.not_));
    }
    for (i, pair) in voice.do_dont.iter().enumerate() {
        texts.push((format!("voice.do_dont[{i}].do"), &pair.r#do));
        texts.push((format!("voice.do_dont[{i}].dont"), &pair.dont));
    }
    out.extend(
        texts
            .iter()
            .filter_map(|(place, text)| keys_problem(place, text, codes)),
    );
    for (code, words) in &voice.banned {
        if !codes.contains(code.as_str()) {
            out.push(format!(
                "voice.banned: {} is not in languages",
                py_repr(code)
            ));
        }
        let mut seen = BTreeSet::new();
        for entry in words {
            // The Vale rule ignores case, so `Utilize` repeats `utilize`.
            if !seen.insert(casefold(&entry.word)) {
                out.push(format!(
                    "voice.banned.{code}: duplicate word {}",
                    py_repr(&entry.word)
                ));
            }
        }
    }
    let spellings: BTreeSet<&str> = voice.spellings.iter().map(String::as_str).collect();
    if spellings.len() != voice.spellings.len() {
        out.push("voice.spellings: duplicate spelling".to_owned());
    }
}

fn development_problems(brand: &Brand, codes: &BTreeSet<&str>, out: &mut Vec<String>) {
    let Some(development) = &brand.development else {
        return;
    };
    let ids: BTreeSet<&str> = development.items.iter().map(|i| i.id.as_str()).collect();
    if ids.len() != development.items.len() {
        out.push("development.items: duplicate id".to_owned());
    }
    for item in &development.items {
        let place = format!("development.items.{}", item.id);
        out.extend(keys_problem(&format!("{place}.title"), &item.title, codes));
        item_problems(brand, item, &place, codes, out);
    }
}

fn item_problems(
    brand: &Brand,
    item: &DevItem,
    place: &str,
    codes: &BTreeSet<&str>,
    out: &mut Vec<String>,
) {
    let variants: BTreeSet<&str> = item.variants.iter().map(|v| v.id.as_str()).collect();
    if variants.len() != item.variants.len() {
        out.push(format!("{place}.variants: duplicate id"));
    }
    if let Some(pick) = item.pick.as_deref().filter(|pick| !variants.contains(pick)) {
        out.push(format!("{place}.pick: unknown variant {}", py_repr(pick)));
    }
    let chosen = item.status == DevStatus::Chosen;
    if chosen && item.became.is_none() {
        out.push(format!(
            "{place}: a chosen item must name the asset it became (`became: <asset id>`)"
        ));
    }
    if let Some(became) = &item.became {
        if !chosen {
            out.push(format!(
                "{place}.became: only a chosen item names the asset it became"
            ));
        }
        if !brand.assets.iter().any(|a| a.id == *became) {
            out.push(format!("{place}.became: unknown asset {}", py_repr(became)));
        }
    }
    let ids: Vec<&str> = item
        .comments
        .iter()
        .filter_map(|c| c.id.as_deref())
        .collect();
    let unique: BTreeSet<&str> = ids.iter().copied().collect();
    if unique.len() != ids.len() {
        out.push(format!("{place}.comments: duplicate id"));
    }
    for (index, comment) in item.comments.iter().enumerate() {
        let spot = format!("{place}.comments[{index}]");
        if let Some(to) = comment
            .reply_to
            .as_deref()
            .filter(|to| !unique.contains(to))
        {
            out.push(format!("{spot}.reply_to: unknown comment {}", py_repr(to)));
        }
        if let CommentBody::PerLanguage(text) = &comment.text {
            out.extend(keys_problem(&format!("{spot}.text"), text, codes));
        }
    }
}

fn reference_problems(brand: &Brand, out: &mut Vec<String>) {
    let role_known = |r: &str| brand.roles.contains_key(r);
    for group in brand.tokens.keys() {
        if ["color", "font", "fonts"].contains(&group.as_str()) {
            out.push(format!(
                "tokens.{group}: the group name is taken by the generated colour and font tokens"
            ));
        }
    }
    let maps = std::iter::once(("colour_map".to_owned(), &brand.colour_map)).chain(
        brand
            .assets
            .iter()
            .map(|a| (format!("assets.{}.colour_map", a.id), &a.colour_map)),
    );
    for (place, table) in maps {
        for token in table.keys().chain(table.values()) {
            if !is_hex(token) && !role_known(token) {
                out.push(format!(
                    "{place}: {} is neither a #RRGGBB colour nor a role",
                    py_repr(token)
                ));
            }
        }
    }
    for pair in &brand.pairs {
        for role in [&pair.fg, &pair.bg] {
            if !role_known(role) {
                out.push(format!("pairs: unknown role {}", py_repr(role)));
            }
        }
    }
    for role in brand.cvd.iter().flat_map(|c| c.groups.iter().flatten()) {
        if !role_known(role) {
            out.push(format!("cvd.groups: unknown role {}", py_repr(role)));
        }
    }
    if !role_known(&brand.icons.background_role) {
        out.push(format!(
            "icons.background_role: unknown role {}",
            py_repr(&brand.icons.background_role)
        ));
    }
    let ids: BTreeSet<&str> = brand.assets.iter().map(|a| a.id.as_str()).collect();
    if ids.len() != brand.assets.len() {
        out.push("assets: duplicate id".to_owned());
    }
}

fn export_problems(brand: &Brand, out: &mut Vec<String>) {
    let mut sorted = crate::model::EXPORT_NAMES.to_vec();
    sorted.sort_unstable();
    let known = sorted.join(", ");
    for name in brand
        .exports
        .iter()
        .filter(|n| !crate::model::EXPORT_NAMES.contains(&n.as_str()))
    {
        out.push(format!(
            "exports: unknown format {} (known: {known}; see `brandforge formats`)",
            py_repr(name)
        ));
    }
    let unique: BTreeSet<&str> = brand.exports.iter().map(String::as_str).collect();
    if unique.len() != brand.exports.len() {
        out.push("exports: duplicate format".to_owned());
    }
    if brand.voice.is_none() {
        for name in brand
            .exports
            .iter()
            .filter(|n| VOICE_EXPORTS.contains(&n.as_str()))
        {
            out.push(format!("exports: {} needs a `voice:` block", py_repr(name)));
        }
    }
}
