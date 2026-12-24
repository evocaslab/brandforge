//! The asset list of a kit (masters and the files `build` derives from them) and the fallback resolver.
//!
//! Port of `src/brandforge/assets.py`; the resolver is pinned by `tests/data/resolve-vectors.json`, which every
//! implementation shares.

use serde::{Deserialize, Serialize, Serializer};

use crate::model::{Asset, Brand, Form, Theme};

const GENERATED_DIR: &str = "generated";

/// At or below this size (px) a mark prefers the small mark (fewer, thicker parts) when the kit has one.
const SMALL_MAX_PX: u32 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RecordTheme {
    Light,
    Dark,
    Any,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetRecord {
    pub id: String,
    pub form: Form,
    pub theme: RecordTheme,
    /// Relative to the kit directory.
    pub path: String,
    #[serde(default)]
    pub generated: bool,
    #[serde(default)]
    pub animated: bool,
    /// Form of the master a derived file comes from; `""` in JSON when there is none.
    #[serde(default, skip_deserializing)]
    pub base: Base,
}

/// The base form of a derived file, or none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Base(pub Option<Form>);

impl Serialize for Base {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            Some(form) => form.serialize(serializer),
            None => serializer.serialize_str(""),
        }
    }
}

/// Python's `Asset.is_animated`: declared animated, of the animated form, or with an `animation`.
pub(crate) fn is_animated(asset: &Asset) -> bool {
    asset.animated || asset.form == Form::Animated || asset.animation.is_some()
}

fn makes_mono(asset: &Asset) -> bool {
    let by_default = matches!(
        asset.form,
        Form::Mark | Form::SmallMark | Form::Still | Form::CircleSafe
    );
    asset.animation.is_none() && asset.mono.unwrap_or(by_default)
}

/// Where the asset lives for consumers: the master, or the animated SVG `build` writes for it.
pub(crate) fn built_path(asset: &Asset, outlined: bool) -> String {
    if asset.animation.is_some() || outlined {
        format!("{GENERATED_DIR}/{}.svg", asset.id)
    } else {
        asset.path.clone()
    }
}

/// Masters as declared plus the variants `build` writes for them, in a stable order. No lockup counts as outlined;
/// see [`records_with`].
#[must_use]
pub fn records(brand: &Brand) -> Vec<AssetRecord> {
    records_with(brand, |_| false)
}

/// As [`records`], where `outlined` says whether a master's `<text>` is drawn as paths into `generated/`. Python
/// sets that flag while the brand loads (`lockup.py`); `crate::build` computes it from the kit.
#[must_use]
pub fn records_with(brand: &Brand, outlined: impl Fn(&Asset) -> bool) -> Vec<AssetRecord> {
    let mut out = Vec::new();
    for asset in &brand.assets {
        let outlined = outlined(asset);
        out.push(AssetRecord {
            id: asset.id.clone(),
            form: asset.form,
            theme: RecordTheme::Any,
            path: built_path(asset, outlined),
            generated: asset.animation.is_some()
                || outlined
                || brand.made.contains_key(&asset.path),
            animated: is_animated(asset),
            base: Base::default(),
        });
        if asset.dark && asset.form != Form::Mono {
            out.push(AssetRecord {
                id: format!("{}-dark", asset.id),
                form: asset.form,
                theme: RecordTheme::Dark,
                path: format!("{GENERATED_DIR}/{}-dark.svg", asset.id),
                generated: true,
                animated: is_animated(asset),
                base: Base::default(),
            });
        }
        if makes_mono(asset) && asset.form != Form::Mono {
            out.push(AssetRecord {
                id: format!("{}-mono", asset.id),
                form: Form::Mono,
                theme: RecordTheme::Any,
                path: format!("{GENERATED_DIR}/{}-mono.svg", asset.id),
                generated: true,
                animated: false,
                base: Base(Some(asset.form)),
            });
        }
    }
    let has_favicon = brand.assets.iter().any(|a| a.form == Form::Favicon);
    if !has_favicon && favicon_source(brand).is_some() {
        out.push(AssetRecord {
            id: "favicon".to_owned(),
            form: Form::Favicon,
            theme: RecordTheme::Any,
            path: format!("{GENERATED_DIR}/favicon.svg"),
            generated: true,
            animated: false,
            base: Base::default(),
        });
    }
    out
}

/// Id of the master the favicon is cut from: the small mark, else the mark.
#[must_use]
pub fn favicon_source(brand: &Brand) -> Option<&str> {
    [Form::SmallMark, Form::Mark]
        .into_iter()
        .find_map(|form| brand.assets.iter().find(|a| a.form == form))
        .map(|asset| asset.id.as_str())
}

/// A form name as asked for; `avatar` is another name for `circle-safe`.
#[must_use]
pub fn parse_form(name: &str) -> Option<Form> {
    Some(match name {
        "mark" => Form::Mark,
        "small-mark" => Form::SmallMark,
        "circle-safe" | "avatar" => Form::CircleSafe,
        "still" => Form::Still,
        "animated" => Form::Animated,
        "maskable" => Form::Maskable,
        "mono" => Form::Mono,
        "favicon" => Form::Favicon,
        "lockup" => Form::Lockup,
        _ => return None,
    })
}

/// The forms tried for a requested form, first match wins. The animated mark falls back to the still, then the mark.
const fn fallbacks(form: Form) -> &'static [Form] {
    match form {
        Form::Mark => &[Form::Mark],
        Form::SmallMark => &[Form::SmallMark, Form::Mark],
        Form::CircleSafe => &[Form::CircleSafe, Form::Mark],
        Form::Still => &[Form::Still, Form::Mark],
        Form::Animated => &[Form::Animated, Form::Still, Form::Mark],
        Form::Maskable => &[Form::Maskable],
        Form::Mono => &[Form::Mono],
        Form::Favicon => &[Form::Favicon, Form::SmallMark, Form::Mark],
        Form::Lockup => &[Form::Lockup, Form::Mark],
    }
}

/// What to show: a form at a display size, on a light or dark page.
#[derive(Debug, Clone, Copy)]
pub struct Request {
    pub form: Form,
    pub size: u32,
    /// `None`: a page that is neither light nor dark takes only the neutral assets.
    pub theme: Option<Theme>,
    pub reduced_motion: bool,
}

/// Pick the asset for a request; `None` when nothing fits. The result is the record and the form that matched.
///
/// Order: the requested form's fallback chain (the animated form skips to the still under reduced motion; a mark at
/// or below 24 px tries the small mark first); within one form the asset made for the theme, then the neutral one.
#[must_use]
pub fn resolve(items: &[AssetRecord], request: Request) -> Option<(&AssetRecord, Form)> {
    let Request {
        form,
        size,
        theme,
        reduced_motion,
    } = request;
    let small = size <= SMALL_MAX_PX;
    let mut chain = fallbacks(form).to_vec();
    if reduced_motion {
        chain.retain(|&name| name != Form::Animated);
    }
    if small && matches!(form, Form::Mark | Form::Still | Form::Lockup) {
        chain.insert(0, Form::SmallMark);
    }
    let mut ordered: Vec<&AssetRecord> = items.iter().collect();
    if form == Form::Mono {
        // Mono files come from several masters: the small mark's at small sizes, otherwise the mark's.
        let order = if small {
            [Form::SmallMark, Form::Mark]
        } else {
            [Form::Mark, Form::SmallMark]
        };
        ordered.sort_by_key(|item| {
            order
                .iter()
                .position(|&base| item.base.0 == Some(base))
                .unwrap_or(order.len())
        });
    }
    let page = match theme {
        Some(Theme::Light) => RecordTheme::Light,
        Some(Theme::Dark) => RecordTheme::Dark,
        None => RecordTheme::Any,
    };
    chain.into_iter().find_map(|name| {
        [page, RecordTheme::Any].into_iter().find_map(|wanted| {
            ordered
                .iter()
                .find(|item| {
                    item.form == name && item.theme == wanted && !(reduced_motion && item.animated)
                })
                .map(|&item| (item, name))
        })
    })
}
