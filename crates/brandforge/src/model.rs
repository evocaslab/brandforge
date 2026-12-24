//! The `brand.yaml` model (schema 1): typed once at the edge, strict (unknown keys are errors).
//!
//! Mirrors `src/brandforge/config.py`. Shape rules live in the types (and the generated JSON Schema); rules across
//! several fields (languages, roles, ids) are in [`crate::rules`], and [`crate::load`] reads a file.

use indexmap::IndexMap;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Text per language code, in the file's order.
pub type Localized = IndexMap<String, String>;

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

impl Preset {
    /// The name the file and the messages use.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::DrawIn => "draw-in",
            Self::DrawFill => "draw-fill",
            Self::Fade => "fade",
            Self::FadeOut => "fade-out",
            Self::Slide => "slide",
            Self::Colour => "colour",
            Self::SettleRotate => "settle-rotate",
            Self::Spin => "spin",
            Self::Pulse => "pulse",
        }
    }

    /// The property a preset drives on the shared per-target timeline; `None`: it cannot share one or loop.
    #[must_use]
    pub const fn channel(self) -> Option<&'static str> {
        match self {
            Self::Fade | Self::FadeOut => Some("opacity"),
            Self::Slide => Some("translate"),
            Self::Colour => Some("paint"),
            Self::DrawIn | Self::DrawFill | Self::SettleRotate | Self::Spin | Self::Pulse => None,
        }
    }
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

impl Animation {
    /// True when a part needs the shared per-target timeline; otherwise each part is its own animation.
    #[must_use]
    pub fn uses_timeline(&self) -> bool {
        self.repeat
            || self.parts.iter().any(|part| {
                matches!(
                    part.preset,
                    Preset::FadeOut | Preset::Slide | Preset::Colour
                ) || part.opacity.is_some()
                    || part.back.is_some()
            })
    }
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
    pub colour_map: IndexMap<String, String>,
    #[serde(default)]
    pub accept_dark_look: bool,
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
    /// The asset the touch icon and icon-192/512 are rendered from, instead of the first `mark`. An opaque
    /// master (its own rounded square) is used as drawn, not composed on the background again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = SLUG))]
    pub source: Option<String>,
}

impl Default for Icons {
    fn default() -> Self {
        Self {
            background_role: paper(),
            source: None,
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
    pub banned: IndexMap<String, Vec<BannedWord>>,
    #[serde(default)]
    #[schemars(inner(regex(pattern = VOICE_WORD)))]
    pub spellings: Vec<String>,
}

/// One brand value: a word, one line on what it means, and one behaviour that shows it.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CoreValue {
    pub word: Localized,
    pub line: Localized,
    pub behaviour: Localized,
    /// What is given up for it, one line.
    #[serde(default)]
    pub costs: Option<Localized>,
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
    pub assets: IndexMap<String, AssetLegal>,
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
    pub files: IndexMap<String, String>,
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
    /// The explorations tab is hidden for a client book unless this is true.
    #[serde(default)]
    pub show_development: bool,
    #[serde(default)]
    pub development_label: Option<Localized>,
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
            show_development: false,
            development_label: None,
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
pub struct TokenGroup(pub IndexMap<String, TokenValue>);

/// The export format names `exports:` may list: the Python registry's names (`brandforge formats`), in its order.
/// A new Python exporter needs its name here; the parity test compares this list with `brand.schema.json`.
pub const EXPORT_NAMES: &[&str] = &["dtcg", "brand-yml", "vale", "design-md"];

/// `exports:` names that need a `voice:` block (the exporter has nothing to write without one).
pub const VOICE_EXPORTS: &[&str] = &["vale"];

/// What the kit is for; it picks the must-have forms and files.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    #[default]
    Web,
    Cli,
    Library,
    Docs,
    /// A GitHub organisation: avatar and profile header.
    Org,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum DevKind {
    Name,
    Mark,
    Lockup,
    Colour,
    Type,
    Image,
    Animation,
    Copy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum DevStatus {
    Idea,
    Exploring,
    Candidate,
    Chosen,
    Rejected,
}

const DATE: &str = r"^\d{4}-\d{2}-\d{2}$";

/// One option of a development item: an image in the kit, a colour set, or a text.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DevVariant {
    #[schemars(regex(pattern = SLUG))]
    pub id: String,
    #[schemars(length(min = 1, max = 80))]
    pub label: String,
    #[schemars(length(min = 1, max = 80))]
    pub author: String,
    #[schemars(regex(pattern = DATE))]
    pub date: String,
    /// An `.svg`, `.png`, `.jpg` or `.jpeg` in the kit.
    #[serde(default)]
    pub path: Option<String>,
    /// A colour set: name to `#RRGGBB`.
    #[serde(default)]
    pub colours: Option<IndexMap<String, String>>,
    #[serde(default)]
    #[schemars(length(min = 1, max = 200))]
    pub text: Option<String>,
}

/// A comment's text: one, or one per language.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum CommentBody {
    One(#[schemars(length(min = 1, max = 2000))] String),
    PerLanguage(Localized),
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DevComment {
    #[serde(default)]
    #[schemars(regex(pattern = SLUG))]
    pub id: Option<String>,
    #[schemars(length(min = 1, max = 80))]
    pub author: String,
    #[schemars(regex(pattern = DATE))]
    pub date: String,
    pub text: CommentBody,
    #[serde(default)]
    #[schemars(regex(pattern = SLUG))]
    pub reply_to: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DevItem {
    #[schemars(regex(pattern = SLUG))]
    pub id: String,
    pub title: Localized,
    pub kind: DevKind,
    pub status: DevStatus,
    #[serde(default)]
    pub variants: Vec<DevVariant>,
    #[serde(default)]
    pub comments: Vec<DevComment>,
    #[serde(default)]
    #[schemars(regex(pattern = SLUG))]
    pub pick: Option<String>,
    #[serde(default)]
    #[schemars(regex(pattern = SLUG))]
    pub became: Option<String>,
}

/// Work in progress: ideas and options with status, variants and comments.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Development {
    #[schemars(length(min = 1))]
    pub items: Vec<DevItem>,
}

/// One copy of a generated file at the place that uses it.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Install {
    /// The file, from `generated/`.
    #[schemars(length(min = 1))]
    pub from: String,
    /// The copy, from the repository root.
    #[schemars(length(min = 1))]
    pub to: String,
}

/// The whole `brand.yaml` (schema 1).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Brand {
    #[serde(rename = "schema")]
    #[schemars(range(min = 1, max = 1))]
    pub schema_version: u8,
    /// A family brand file, relative to this file.
    #[serde(default)]
    #[schemars(length(min = 1))]
    pub extends: Option<String>,
    #[serde(default)]
    pub profile: Profile,
    pub name: Localized,
    pub tagline: Localized,
    /// The descriptor, the same text as the registry and GitHub description; the tagline must differ from it.
    #[serde(default)]
    pub description: Option<Localized>,
    pub mission: Localized,
    pub vision: Localized,
    #[serde(default)]
    #[schemars(length(min = 1, max = 5))]
    pub values: Option<Vec<CoreValue>>,
    #[schemars(length(min = 1))]
    pub languages: Vec<Language>,
    #[schemars(regex(pattern = LANG))]
    pub default_language: String,
    #[schemars(length(min = 1))]
    #[schemars(extend("propertyNames" = {"pattern": "^[a-z][a-z0-9-]*$"}))]
    pub roles: IndexMap<String, Role>,
    #[serde(default)]
    pub pairs: Vec<Pair>,
    #[serde(default)]
    #[schemars(extend("propertyNames" = {"pattern": "^[a-z][a-z0-9-]*$"}))]
    pub fonts: IndexMap<String, Font>,
    #[serde(default)]
    #[schemars(length(min = 1))]
    pub required_chars: Option<String>,
    // May be empty: a library kit with no mark of its own carries the umbrella colours and the plain name.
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
    pub colour_map: IndexMap<String, String>,
    #[serde(default)]
    #[schemars(extend("propertyNames" = {"pattern": "^[a-z][a-z0-9-]*$"}))]
    pub tokens: IndexMap<String, TokenGroup>,
    /// Extra export formats `build` writes; always-on ones need no entry.
    #[serde(default)]
    #[schemars(extend(
        "uniqueItems" = true,
        "items" = {"type": "string", "enum": EXPORT_NAMES},
    ))]
    pub exports: Vec<String>,
    #[serde(default)]
    pub development: Option<Development>,
    /// Copies of generated files that `build --install` writes and `build --check` compares.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub install: Vec<Install>,
    /// Directories (relative to the kit) of the `extends:` chain; inherited files may live there.
    #[serde(skip)]
    pub family_dirs: Vec<String>,
    /// Path to SVG text of the assets drawn by `mark:` (see [`crate::light`]): no file of theirs is a source.
    #[serde(skip)]
    pub made: IndexMap<String, String>,
    /// Text without a font file of the kit is drawn with the font in the binary (set by `mark:`).
    #[serde(skip)]
    pub built_in_font: bool,
    /// What `mark:` asked for and did not get; `check`, `build` and `init` print it.
    #[serde(skip)]
    pub notices: Vec<crate::light::Notice>,
    /// The kit (or its family) names a `profile:`; without one it counts as `web` and `check` says so.
    #[serde(skip)]
    pub profile_given: bool,
    /// What the generated mark looks like; `None` for a drawn mark.
    #[serde(skip)]
    pub tile: Option<crate::light::Tile>,
    /// How the generated mark comes in (`mark.motion`); `None` when the mark is not generated or stays still.
    #[serde(skip)]
    pub motion: Option<crate::motion::Motion>,
}

/// The JSON Schema (Draft 2020-12) of `brand.yaml`, generated from the types.
#[must_use]
pub fn json_schema() -> serde_json::Value {
    serde_json::to_value(schemars::schema_for!(Brand)).unwrap_or(serde_json::Value::Null)
}
