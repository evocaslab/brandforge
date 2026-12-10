//! The `brand.yaml` model (schema 1): typed once at the edge, strict (unknown keys are errors).
//!
//! Mirrors `src/brandforge/config.py`. Shape rules live in the types (and the generated JSON Schema); rules across
//! several fields (languages, roles, ids) are in [`Brand::problems`].

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Text per language code.
pub type Localized = BTreeMap<String, String>;

const HEX: &str = r"^#[0-9A-Fa-f]{6}$";
const SLUG: &str = r"^[a-z][a-z0-9-]*$";
const LANG: &str = r"^[a-z]{2,3}(-[A-Za-z0-9]+)*$";
const SPDX: &str = r"^(LicenseRef-[A-Za-z0-9.\-]+|[A-Za-z0-9][A-Za-z0-9.\-+]*)$";
const SELECTOR: &str = r"^[#.][A-Za-z_][\w-]*$";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Form {
    Mark,
    SmallMark,
    CircleSafe,
    Still,
    Animated,
    Maskable,
    Mono,
    Favicon,
    Lockup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum PairKind {
    Text,
    LargeText,
    Ui,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum PairLevel {
    Aa,
    Aaa,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Language {
    #[schemars(regex(pattern = LANG))]
    pub code: String,
    #[schemars(length(min = 1, max = 4))]
    pub label: String,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Role {
    #[schemars(regex(pattern = HEX))]
    pub light: String,
    #[schemars(regex(pattern = HEX))]
    pub dark: String,
    #[serde(default)]
    pub meaning: Option<Localized>,
}

fn both_themes() -> Vec<Theme> {
    vec![Theme::Light, Theme::Dark]
}
const fn kind_text() -> PairKind {
    PairKind::Text
}
const fn level_aa() -> PairLevel {
    PairLevel::Aa
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Pair {
    #[schemars(regex(pattern = SLUG))]
    pub fg: String,
    #[schemars(regex(pattern = SLUG))]
    pub bg: String,
    #[serde(default = "kind_text")]
    pub kind: PairKind,
    #[serde(default = "level_aa")]
    pub level: PairLevel,
    #[serde(default, rename = "use")]
    pub use_: String,
    #[serde(default = "both_themes")]
    pub themes: Vec<Theme>,
}

/// A font weight: a number 1..=1000 or a string such as `"400"` or `"100 900"`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Weight {
    Number(#[schemars(range(min = 1, max = 1000))] u16),
    Text(#[schemars(regex(pattern = r"^\d{1,4}( \d{1,4})?$"))] String),
}

const fn weight_400() -> Weight {
    Weight::Number(400)
}
const fn style_normal() -> FontStyle {
    FontStyle::Normal
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum FontStyle {
    Normal,
    Italic,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FontFile {
    #[schemars(length(min = 1))]
    pub path: String,
    #[serde(default = "weight_400")]
    pub weight: Weight,
    #[serde(default = "style_normal")]
    pub style: FontStyle,
    #[serde(default)]
    #[schemars(regex(
        pattern = r"^U\+[0-9A-Fa-f?]{1,6}(-[0-9A-Fa-f]{1,6})?(\s*,\s*U\+[0-9A-Fa-f?]{1,6}(-[0-9A-Fa-f]{1,6})?)*$"
    ))]
    pub unicode_range: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Font {
    #[schemars(length(min = 1))]
    pub family: String,
    #[schemars(length(min = 1))]
    pub fallback: Vec<String>,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub files: Vec<FontFile>,
    #[serde(default)]
    pub license_file: Option<String>,
    #[serde(default)]
    #[schemars(length(min = 1))]
    pub required_chars: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Preset {
    DrawIn,
    DrawFill,
    Fade,
    FadeOut,
    Slide,
    Colour,
    SettleRotate,
    Spin,
    Pulse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Replay {
    Hover,
    Focus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Cw,
    Ccw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SpinEnd {
    Settle,
    Idle,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AnimPart {
    #[schemars(regex(pattern = SELECTOR))]
    pub target: String,
    pub preset: Preset,
    #[serde(default)]
    #[schemars(range(min = 0))]
    pub start: f64,
    #[serde(default)]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub duration: Option<f64>,
    #[serde(default)]
    #[schemars(regex(pattern = r"^[A-Za-z0-9(),.\- ]+$"))]
    pub ease: Option<String>,
    #[serde(default)]
    pub from_angle: Option<f64>,
    #[serde(default)]
    #[schemars(length(min = 2, max = 2))]
    pub origin: Option<Vec<f64>>,
    #[serde(default)]
    pub direction: Option<Direction>,
    #[serde(default)]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub speed: Option<f64>,
    #[serde(default)]
    #[schemars(range(min = 0))]
    pub spin_up: Option<f64>,
    #[serde(default)]
    #[schemars(range(min = 0))]
    pub settle: Option<f64>,
    #[serde(default)]
    pub end: Option<SpinEnd>,
    #[serde(default)]
    #[schemars(range(min = 1, max = 10))]
    pub count: Option<u8>,
    #[serde(default)]
    #[schemars(range(max = 2), extend("exclusiveMinimum" = 1))]
    pub scale: Option<f64>,
    #[serde(default)]
    #[schemars(length(min = 2, max = 2))]
    pub from_offset: Option<Vec<f64>>,
    #[serde(default)]
    #[schemars(length(min = 2, max = 2))]
    pub to_offset: Option<Vec<f64>>,
    #[serde(default)]
    #[schemars(range(min = 0, max = 1))]
    pub opacity: Option<f64>,
    #[serde(default)]
    #[schemars(regex(pattern = "^#[0-9A-Fa-f]{6}$"))]
    pub from_colour: Option<String>,
    #[serde(default)]
    #[schemars(regex(pattern = "^#[0-9A-Fa-f]{6}$"))]
    pub to_colour: Option<String>,
    #[serde(default)]
    pub back: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Animation {
    #[schemars(range(max = 30), extend("exclusiveMinimum" = 0))]
    pub duration: f64,
    #[schemars(length(min = 1))]
    pub parts: Vec<AnimPart>,
    #[serde(default)]
    pub replay: Vec<Replay>,
    #[serde(default, rename = "loop")]
    pub repeat: bool,
    #[serde(default)]
    pub still: Option<Still>,
}

/// The frame shown without motion: the end state, or a time in seconds.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Still {
    End(EndWord),
    At(#[schemars(range(min = 0))] f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum EndWord {
    End,
}

const fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Asset {
    #[schemars(regex(pattern = SLUG))]
    pub id: String,
    pub form: Form,
    pub path: String,
    #[serde(default)]
    pub label: Option<Localized>,
    #[serde(default)]
    pub note: Option<Localized>,
    #[serde(default)]
    pub animated: bool,
    #[serde(default)]
    pub animation: Option<Animation>,
    #[serde(default = "yes")]
    pub dark: bool,
    #[serde(default)]
    pub dark_path: Option<String>,
    #[serde(default)]
    pub colour_map: BTreeMap<String, String>,
    #[serde(default)]
    pub mono: Option<bool>,
    #[serde(default)]
    #[schemars(range(min = 1))]
    pub max_bytes: Option<u64>,
    #[serde(default)]
    #[schemars(range(max = 0.5), extend("exclusiveMinimum" = 0))]
    pub safe_radius: Option<f64>,
}

const fn svg_budget() -> u64 {
    8192
}
const fn animated_budget() -> u64 {
    16384
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Budgets {
    #[serde(default = "svg_budget")]
    #[schemars(range(min = 1))]
    pub svg_bytes: u64,
    #[serde(default = "animated_budget")]
    #[schemars(range(min = 1))]
    pub animated_svg_bytes: u64,
}

impl Default for Budgets {
    fn default() -> Self {
        Self {
            svg_bytes: svg_budget(),
            animated_svg_bytes: animated_budget(),
        }
    }
}

fn paper() -> String {
    "paper".to_owned()
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Icons {
    #[serde(default = "paper")]
    #[schemars(regex(pattern = SLUG))]
    pub background_role: String,
}

impl Default for Icons {
    fn default() -> Self {
        Self {
            background_role: paper(),
        }
    }
}

/// A per-asset override of the kit's artwork licence.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AssetLegal {
    #[schemars(regex(pattern = SPDX))]
    pub artwork_license: String,
    #[serde(default)]
    pub license_file: Option<String>,
}

/// A voice text or word: not empty, no space at either end.
const VOICE_WORD: &str = r"^\S([\s\S]*\S)?$";

/// A personality adjective with the opposite it must not slide into.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Trait {
    #[serde(rename = "is")]
    pub is_: Localized,
    #[serde(rename = "not")]
    pub not_: Localized,
}

/// A writing rule as a pair of examples, per language.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DoDont {
    pub r#do: Localized,
    pub dont: Localized,
}

/// A word the brand does not use, with an optional replacement.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BannedWord {
    #[schemars(regex(pattern = VOICE_WORD))]
    pub word: String,
    #[serde(default)]
    #[schemars(regex(pattern = VOICE_WORD))]
    pub r#use: Option<String>,
}

/// How the brand writes: personality, do/don't, banned words per language, product-name spellings.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Voice {
    #[serde(default)]
    pub personality: Vec<Trait>,
    #[serde(default)]
    pub do_dont: Vec<DoDont>,
    #[serde(default)]
    pub banned: BTreeMap<String, Vec<BannedWord>>,
    #[serde(default)]
    #[schemars(inner(regex(pattern = VOICE_WORD)))]
    pub spellings: Vec<String>,
}

/// Who owns the marks and under which terms the artwork may be reused.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Legal {
    #[schemars(length(min = 1))]
    pub owner: String,
    #[schemars(regex(pattern = SPDX))]
    pub artwork_license: String,
    #[serde(default)]
    pub license_file: Option<String>,
    #[serde(default)]
    pub trademark: Option<Localized>,
    #[serde(default)]
    #[schemars(extend("propertyNames" = {"pattern": "^[a-z][a-z0-9-]*$"}))]
    pub assets: BTreeMap<String, AssetLegal>,
}

const fn ten() -> f64 {
    10.0
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Cvd {
    #[serde(default)]
    pub groups: Vec<Vec<String>>,
    #[serde(default = "ten")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub min_delta_e: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Treatment {
    Normal,
    Stretch,
    Rotate,
    Recolour,
    Effects,
    LowContrast,
    Tiny,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    #[schemars(length(min = 1))]
    pub name: String,
    #[serde(default)]
    pub chosen: bool,
    #[serde(default)]
    pub note: Option<Localized>,
}

fn mark() -> String {
    "mark".to_owned()
}
const fn quarter() -> f64 {
    0.25
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ClearSpace {
    #[serde(default = "mark")]
    pub asset: String,
    #[serde(default = "quarter")]
    #[schemars(range(max = 1), extend("exclusiveMinimum" = 0))]
    pub fraction: f64,
    #[serde(default)]
    pub note: Option<Localized>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MinSize {
    pub asset: String,
    #[schemars(range(min = 1))]
    pub px: u32,
    #[serde(default)]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub mm: Option<f64>,
    #[serde(default)]
    pub note: Option<Localized>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum RuleKind {
    Do,
    Dont,
}

const fn treatment_normal() -> Treatment {
    Treatment::Normal
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub kind: RuleKind,
    pub text: Localized,
    #[serde(default = "mark")]
    pub asset: String,
    #[serde(default = "treatment_normal")]
    pub treatment: Treatment,
    /// A colour role as the background of the example; `on` is accepted as an alias.
    #[serde(default, alias = "on")]
    pub background: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Usage {
    #[serde(default)]
    pub clear_space: Option<ClearSpace>,
    #[serde(default)]
    pub min_sizes: Vec<MinSize>,
    #[serde(default)]
    pub rules: Vec<Rule>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Download {
    pub path: String,
    pub label: Localized,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Section {
    #[schemars(regex(pattern = SLUG))]
    pub id: String,
    pub title: Localized,
    #[schemars(extend("propertyNames" = {"pattern": "^[a-z]{2,3}(-[A-Za-z0-9]+)*$"}))]
    pub files: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Audience {
    Developer,
    Client,
}

const fn developer() -> Audience {
    Audience::Developer
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Book {
    #[serde(default)]
    pub story: Option<Localized>,
    #[serde(default)]
    pub candidates: Vec<Candidate>,
    #[serde(default)]
    pub usage: Option<Usage>,
    #[serde(default)]
    pub downloads: Vec<Download>,
    #[serde(default)]
    pub sections: Vec<Section>,
    #[serde(default = "yes")]
    pub footer: bool,
    #[serde(default = "developer")]
    pub audience: Audience,
}

impl Default for Book {
    fn default() -> Self {
        Self {
            story: None,
            candidates: vec![],
            usage: None,
            downloads: vec![],
            sections: vec![],
            footer: true,
            audience: Audience::Developer,
        }
    }
}

/// A non-colour token value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum TokenValue {
    Int(i64),
    Float(f64),
    Text(String),
}

/// One group of non-colour tokens (radius, spacing, ...): number or text values. A name may start with a digit
/// (`space: {"1": 4px}`, `text: {2xl: 2.25rem}`): it is only the tail of `--<group>-<name>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
#[schemars(extend("propertyNames" = {"pattern": "^[a-z0-9][a-z0-9-]*$"}))]
pub struct TokenGroup(pub BTreeMap<String, TokenValue>);

/// The export format names `exports:` may list: the Python registry's names (`brandforge formats`), in its order.
/// A new Python exporter needs its name here; the parity test compares this list with `brand.schema.json`.
pub const EXPORT_NAMES: &[&str] = &["dtcg", "brand-yml", "vale", "design-md"];

/// `exports:` names that need a `voice:` block (the exporter has nothing to write without one).
pub const VOICE_EXPORTS: &[&str] = &["vale"];

/// The whole `brand.yaml` (schema 1).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Brand {
    #[serde(rename = "schema")]
    #[schemars(range(min = 1, max = 1))]
    pub schema_version: u8,
    pub name: Localized,
    pub tagline: Localized,
    pub mission: Localized,
    pub vision: Localized,
    #[schemars(length(min = 1))]
    pub languages: Vec<Language>,
    #[schemars(regex(pattern = LANG))]
    pub default_language: String,
    #[schemars(length(min = 1))]
    #[schemars(extend("propertyNames" = {"pattern": "^[a-z][a-z0-9-]*$"}))]
    pub roles: BTreeMap<String, Role>,
    #[serde(default)]
    pub pairs: Vec<Pair>,
    #[serde(default)]
    #[schemars(extend("propertyNames" = {"pattern": "^[a-z][a-z0-9-]*$"}))]
    pub fonts: BTreeMap<String, Font>,
    #[serde(default)]
    #[schemars(length(min = 1))]
    pub required_chars: Option<String>,
    #[schemars(length(min = 1))]
    pub assets: Vec<Asset>,
    #[serde(default)]
    pub budgets: Budgets,
    #[serde(default)]
    pub icons: Icons,
    #[serde(default)]
    pub book: Book,
    #[serde(default)]
    pub cvd: Option<Cvd>,
    #[serde(default)]
    pub legal: Option<Legal>,
    #[serde(default)]
    pub voice: Option<Voice>,
    #[serde(default)]
    pub colour_map: BTreeMap<String, String>,
    #[serde(default)]
    #[schemars(extend("propertyNames" = {"pattern": "^[a-z][a-z0-9-]*$"}))]
    pub tokens: BTreeMap<String, TokenGroup>,
    /// Extra export formats `build` writes; always-on ones need no entry.
    #[serde(default)]
    #[schemars(extend(
        "uniqueItems" = true,
        "items" = {"type": "string", "enum": EXPORT_NAMES},
    ))]
    pub exports: Vec<String>,
}

fn is_hex(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(u8::is_ascii_hexdigit)
}

impl Brand {
    /// Cross-field problems, one line each, in the Python tool's wording; empty when consistent.
    #[must_use]
    pub fn problems(&self) -> Vec<String> {
        let codes: BTreeSet<&str> = self.languages.iter().map(|l| l.code.as_str()).collect();
        let mut out = Vec::new();
        if codes.len() != self.languages.len() {
            out.push("languages: duplicate code".to_owned());
        }
        if !codes.contains(self.default_language.as_str()) {
            out.push(format!(
                "default_language {:?} is not in languages",
                self.default_language
            ));
        }
        let mut texts: Vec<(String, &Localized)> = vec![
            ("name".into(), &self.name),
            ("tagline".into(), &self.tagline),
            ("mission".into(), &self.mission),
            ("vision".into(), &self.vision),
        ];
        for (key, role) in &self.roles {
            if let Some(text) = &role.meaning {
                texts.push((format!("roles.{key}.meaning"), text));
            }
        }
        for asset in &self.assets {
            if let Some(text) = &asset.label {
                texts.push((format!("assets.{}.label", asset.id), text));
            }
            if let Some(text) = &asset.note {
                texts.push((format!("assets.{}.note", asset.id), text));
            }
        }
        if let Some(text) = &self.book.story {
            texts.push(("book.story".into(), text));
        }
        for (i, cand) in self.book.candidates.iter().enumerate() {
            if let Some(text) = &cand.note {
                texts.push((format!("book.candidates[{i}].note"), text));
            }
        }
        if let Some(usage) = &self.book.usage {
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
        for (i, download) in self.book.downloads.iter().enumerate() {
            texts.push((format!("book.downloads[{i}].label"), &download.label));
        }
        for section in &self.book.sections {
            texts.push((
                format!("book.sections.{}.title", section.id),
                &section.title,
            ));
        }
        for (place, text) in texts {
            let keys: BTreeSet<&str> = text.keys().map(String::as_str).collect();
            if keys != codes {
                out.push(format!(
                    "{place}: keys {:?} must equal languages {:?}",
                    keys.iter().collect::<Vec<_>>(),
                    codes.iter().collect::<Vec<_>>()
                ));
            }
        }
        self.reference_problems(&mut out);
        out
    }

    fn reference_problems(&self, out: &mut Vec<String>) {
        let known: BTreeSet<&str> = self.assets.iter().map(|a| a.id.as_str()).collect();
        let role_known = |r: &str| self.roles.contains_key(r);
        for group in self.tokens.keys() {
            if ["color", "font", "fonts"].contains(&group.as_str()) {
                out.push(format!("tokens.{group}: the group name is taken by the generated colour and font tokens"));
            }
        }
        let maps = std::iter::once(("colour_map".to_owned(), &self.colour_map)).chain(
            self.assets
                .iter()
                .map(|a| (format!("assets.{}.colour_map", a.id), &a.colour_map)),
        );
        for (place, table) in maps {
            for token in table.keys().chain(table.values()) {
                if !is_hex(token) && !role_known(token) {
                    out.push(format!(
                        "{place}: {token:?} is neither a #RRGGBB colour nor a role"
                    ));
                }
            }
        }
        for pair in &self.pairs {
            for role in [&pair.fg, &pair.bg] {
                if !role_known(role) {
                    out.push(format!("pairs: unknown role {role:?}"));
                }
            }
        }
        for role in self.cvd.iter().flat_map(|c| c.groups.iter().flatten()) {
            if !role_known(role) {
                out.push(format!("cvd.groups: unknown role {role:?}"));
            }
        }
        if !role_known(&self.icons.background_role) {
            out.push(format!(
                "icons.background_role: unknown role {:?}",
                self.icons.background_role
            ));
        }
        if known.len() != self.assets.len() {
            out.push("assets: duplicate id".to_owned());
        }
        if let Some(usage) = &self.book.usage {
            let mut refs: Vec<(&str, &str)> = vec![];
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
                    out.push(format!("{place}: unknown asset {id:?}"));
                }
            }
            for rule in &usage.rules {
                if let Some(bg) = rule.background.as_deref().filter(|bg| !role_known(bg)) {
                    out.push(format!("book.usage.rules.background: unknown role {bg:?}"));
                }
            }
        }
        let codes: BTreeSet<&str> = self.languages.iter().map(|l| l.code.as_str()).collect();
        let mut section_ids = BTreeSet::new();
        for section in &self.book.sections {
            let place = format!("book.sections.{}.files", section.id);
            if !section.files.contains_key(&self.default_language) {
                out.push(format!("{place}: needs the default language"));
            }
            for code in section.files.keys().filter(|c| !codes.contains(c.as_str())) {
                out.push(format!("{place}: {code:?} is not in languages"));
            }
            section_ids.insert(section.id.as_str());
        }
        if section_ids.len() != self.book.sections.len() {
            out.push("book.sections: duplicate id".to_owned());
        }
        self.export_problems(out);
    }

    fn export_problems(&self, out: &mut Vec<String>) {
        let mut sorted = EXPORT_NAMES.to_vec();
        sorted.sort_unstable();
        let known = sorted.join(", ");
        for name in self
            .exports
            .iter()
            .filter(|n| !EXPORT_NAMES.contains(&n.as_str()))
        {
            out.push(format!(
                "exports: unknown format {name:?} (known: {known}; see `brandforge formats`)"
            ));
        }
        let unique: BTreeSet<&str> = self.exports.iter().map(String::as_str).collect();
        if unique.len() != self.exports.len() {
            out.push("exports: duplicate format".to_owned());
        }
        if self.voice.is_none() {
            for name in self
                .exports
                .iter()
                .filter(|n| VOICE_EXPORTS.contains(&n.as_str()))
            {
                out.push(format!("exports: {name:?} needs a `voice:` block"));
            }
        }
    }
}

/// Why a `brand.yaml` was refused.
#[derive(Debug)]
pub enum LoadError {
    /// Not YAML, or the YAML does not fit the model (message from the parser).
    Parse(String),
    /// Parsed, but cross-field rules failed.
    Inconsistent(Vec<String>),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Parse(msg) => write!(f, "{msg}"),
            Self::Inconsistent(list) => write!(f, "{}", list.join("; ")),
        }
    }
}

impl std::error::Error for LoadError {}

/// Parse `brand.yaml` text into the model and check the cross-field rules.
///
/// # Errors
/// [`LoadError::Parse`] when the text is not YAML or does not fit the model, [`LoadError::Inconsistent`] when the
/// cross-field rules fail.
pub fn parse_brand(text: &str) -> Result<Brand, LoadError> {
    let brand: Brand = serde_saphyr::from_str(text).map_err(|e| LoadError::Parse(e.to_string()))?;
    let problems = brand.problems();
    if problems.is_empty() {
        Ok(brand)
    } else {
        Err(LoadError::Inconsistent(problems))
    }
}

/// The JSON Schema (Draft 2020-12) of `brand.yaml`, generated from the types.
#[must_use]
pub fn json_schema() -> serde_json::Value {
    serde_json::to_value(schemars::schema_for!(Brand)).unwrap_or(serde_json::Value::Null)
}
