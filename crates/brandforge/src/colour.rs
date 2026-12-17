//! WCAG 2.2 contrast and colour-vision-deficiency distances. Pure functions, no I/O.
//!
//! Port of `src/brandforge/contrast.py` and `cvd.py`; `tests/parity_colour.rs` compares both with vectors the Python
//! reference computes. Simulation: Machado, Oliveira & Fernandes 2009, severity 1.0, applied to linear RGB.
//! Distance: CIEDE2000 (Sharma, Wu & Dalal 2005) in CIELAB, D65 white.

use std::collections::BTreeSet;

use serde::Serialize;

use crate::model::{Brand, PairKind, PairLevel, Role, Theme};

/// An opaque sRGB colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub [u8; 3]);

impl Rgb {
    /// `#RRGGBB`, in either case; `None` for anything else.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#')?;
        if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let channel = |at: usize| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok();
        Some(Self([channel(0)?, channel(2)?, channel(4)?]))
    }

    /// `#RRGGBB` in upper case.
    #[must_use]
    pub fn hex(self) -> String {
        let [r, g, b] = self.0;
        format!("#{r:02X}{g:02X}{b:02X}")
    }

    fn linear(self) -> [f64; 3] {
        self.0.map(|channel| {
            let c = f64::from(channel) / 255.0;
            if c <= 0.040_45 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        })
    }

    /// WCAG relative luminance.
    #[must_use]
    pub fn luminance(self) -> f64 {
        let [r, g, b] = self.linear();
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    /// CIELAB (D65) as `[L, a, b]`.
    #[must_use]
    pub fn lab(self) -> [f64; 3] {
        const WHITE: [f64; 3] = [0.950_47, 1.0, 1.088_83];
        let [red, green, blue] = self.linear();
        let x = 0.412_456_4 * red + 0.357_576_1 * green + 0.180_437_5 * blue;
        let y = 0.212_672_9 * red + 0.715_152_2 * green + 0.072_175_0 * blue;
        let z = 0.019_333_9 * red + 0.119_192_0 * green + 0.950_304_1 * blue;
        let curve = |t: f64| {
            if t > (6.0_f64 / 29.0).powi(3) {
                t.powf(1.0 / 3.0)
            } else {
                t / (3.0 * (6.0_f64 / 29.0).powi(2)) + 4.0 / 29.0
            }
        };
        let (fx, fy, fz) = (
            curve(x / WHITE[0]),
            curve(y / WHITE[1]),
            curve(z / WHITE[2]),
        );
        [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
    }

    /// The colour as seen with the given deficiency.
    #[must_use]
    pub fn simulate(self, kind: Deficiency) -> Self {
        let linear = self.linear();
        Self(
            kind.matrix()
                .map(|row| from_linear(row.iter().zip(linear).map(|(m, v)| m * v).sum())),
        )
    }
}

fn from_linear(value: f64) -> u8 {
    let v = value.clamp(0.0, 1.0);
    let c = if v <= 0.003_130_8 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    // Python's `round`: ties to even. The search is the cast-free way from a float in 0..=255 to a byte.
    let rounded = (c * 255.0).round_ties_even();
    (0..=u8::MAX)
        .find(|&n| f64::from(n) >= rounded)
        .unwrap_or(u8::MAX)
}

/// WCAG contrast ratio of two colours, 1 to 21.
#[must_use]
pub fn ratio(first: Rgb, second: Rgb) -> f64 {
    let (a, b) = (first.luminance(), second.luminance());
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The minimum ratio for a pair. Thresholds are exact (4.49 fails 4.5); UI components have no AAA criterion.
#[must_use]
pub const fn threshold(kind: PairKind, level: PairLevel) -> f64 {
    match (kind, level) {
        (PairKind::Text, PairLevel::Aaa) => 7.0,
        (PairKind::Text, PairLevel::Aa) | (PairKind::LargeText, PairLevel::Aaa) => 4.5,
        (PairKind::LargeText, PairLevel::Aa) | (PairKind::Ui, _) => 3.0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deficiency {
    Protanopia,
    Deuteranopia,
    Tritanopia,
}

impl Deficiency {
    pub const ALL: [Self; 3] = [Self::Protanopia, Self::Deuteranopia, Self::Tritanopia];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Protanopia => "protanopia",
            Self::Deuteranopia => "deuteranopia",
            Self::Tritanopia => "tritanopia",
        }
    }

    /// Rows act on linear (r, g, b).
    const fn matrix(self) -> [[f64; 3]; 3] {
        match self {
            Self::Protanopia => [
                [0.152_286, 1.052_583, -0.204_868],
                [0.114_503, 0.786_281, 0.099_216],
                [-0.003_882, -0.048_116, 1.051_998],
            ],
            Self::Deuteranopia => [
                [0.367_322, 0.860_646, -0.227_968],
                [0.280_085, 0.672_501, 0.047_413],
                [-0.011_820, 0.042_940, 0.968_881],
            ],
            Self::Tritanopia => [
                [1.255_528, -0.076_749, -0.178_779],
                [-0.078_411, 0.930_809, 0.147_602],
                [0.004_733, 0.691_367, 0.303_900],
            ],
        }
    }
}

/// CIEDE2000 between two colours.
#[must_use]
pub fn delta_e(first: Rgb, second: Rgb) -> f64 {
    delta_e2000(first.lab(), second.lab())
}

fn hue(a: f64, b: f64, chroma: f64) -> f64 {
    if chroma == 0.0 {
        0.0
    } else {
        b.atan2(a).to_degrees().rem_euclid(360.0)
    }
}

/// CIEDE2000 between two CIELAB colours. The names follow the paper (`p` is "prime", `m` is "mean").
fn delta_e2000([l1, a1, b1]: [f64; 3], [l2, a2, b2]: [f64; 3]) -> f64 {
    let pow7 = 25.0_f64.powi(7);
    let chroma_mean7 = f64::midpoint(a1.hypot(b1), a2.hypot(b2)).powi(7);
    let stretch = 1.0 + 0.5 * (1.0 - (chroma_mean7 / (chroma_mean7 + pow7)).sqrt());
    let (ap1, ap2) = (stretch * a1, stretch * a2);
    let (cp1, cp2) = (ap1.hypot(b1), ap2.hypot(b2));
    let (hp1, hp2) = (hue(ap1, b1, cp1), hue(ap2, b2, cp2));
    let (delta_l, delta_c) = (l2 - l1, cp2 - cp1);
    let grey = cp1 * cp2 == 0.0;
    let delta_hue = if grey {
        0.0
    } else {
        let raw = hp2 - hp1;
        raw - 360.0 * (raw / 360.0).round_ties_even()
    };
    let delta_h = 2.0 * (cp1 * cp2).sqrt() * (delta_hue / 2.0).to_radians().sin();
    let (lm, cm) = (f64::midpoint(l1, l2), f64::midpoint(cp1, cp2));
    let sum = hp1 + hp2;
    let hm = if grey {
        sum
    } else if (hp1 - hp2).abs() <= 180.0 {
        sum / 2.0
    } else if sum < 360.0 {
        f64::midpoint(sum, 360.0)
    } else {
        f64::midpoint(sum, -360.0)
    };
    let cos = |degrees: f64| degrees.to_radians().cos();
    let weight = 1.0 - 0.17 * cos(hm - 30.0) + 0.24 * cos(2.0 * hm) + 0.32 * cos(3.0 * hm + 6.0)
        - 0.20 * cos(4.0 * hm - 63.0);
    let scale_l = 1.0 + 0.015 * (lm - 50.0).powi(2) / (20.0 + (lm - 50.0).powi(2)).sqrt();
    let scale_c = 1.0 + 0.045 * cm;
    let scale_h = 1.0 + 0.015 * cm * weight;
    let rotation = -2.0
        * (cm.powi(7) / (cm.powi(7) + pow7)).sqrt()
        * (60.0 * (-((hm - 275.0) / 25.0).powi(2)).exp())
            .to_radians()
            .sin();
    let (term_l, term_c, term_h) = (delta_l / scale_l, delta_c / scale_c, delta_h / scale_h);
    (term_l.powi(2) + term_c.powi(2) + term_h.powi(2) + rotation * term_c * term_h).sqrt()
}

/// One declared pair in one theme.
#[derive(Debug, Clone, Serialize)]
pub struct ContrastRow {
    pub theme: Theme,
    pub fg: String,
    pub bg: String,
    pub fg_hex: String,
    pub bg_hex: String,
    pub kind: PairKind,
    pub level: PairLevel,
    pub ratio: f64,
    pub required: f64,
    pub passes_declared: bool,
    pub passes_aa: bool,
    pub passes_aaa: bool,
    #[serde(rename = "use")]
    pub use_: String,
}

fn value(role: &Role, theme: Theme) -> Option<Rgb> {
    Rgb::parse(match theme {
        Theme::Light => &role.light,
        Theme::Dark => &role.dark,
    })
}

fn role_value(brand: &Brand, role: &str, theme: Theme) -> Option<Rgb> {
    value(brand.roles.get(role)?, theme)
}

/// Every declared pair in every theme it names, in declaration order. A pair that names an unknown role or a bad
/// colour has no row: [`Brand::problems`] reports those, and `parse_brand` refuses such a kit.
#[must_use]
pub fn contrast_rows(brand: &Brand) -> Vec<ContrastRow> {
    let mut rows = Vec::new();
    for pair in &brand.pairs {
        for &theme in &pair.themes {
            let (Some(fg), Some(bg)) = (
                role_value(brand, &pair.fg, theme),
                role_value(brand, &pair.bg, theme),
            ) else {
                continue;
            };
            let found = ratio(fg, bg);
            let required = threshold(pair.kind, pair.level);
            rows.push(ContrastRow {
                theme,
                fg: pair.fg.clone(),
                bg: pair.bg.clone(),
                fg_hex: fg.hex(),
                bg_hex: bg.hex(),
                kind: pair.kind,
                level: pair.level,
                ratio: found,
                required,
                passes_declared: found >= required,
                passes_aa: found >= threshold(pair.kind, PairLevel::Aa),
                passes_aaa: found >= threshold(pair.kind, PairLevel::Aaa),
                use_: pair.use_.clone(),
            });
        }
    }
    rows
}

/// The roles checked when `cvd.groups` is not declared.
const DEFAULT_ROLES: [&str; 5] = ["success", "warning", "danger", "info", "primary"];
const DEFAULT_MIN_DELTA_E: f64 = 10.0;

/// Two roles in one theme, seen with normal vision or one deficiency.
#[derive(Debug, Clone, Serialize)]
pub struct CvdRow {
    pub theme: Theme,
    /// `normal` or a [`Deficiency::name`].
    pub simulation: &'static str,
    pub first: String,
    pub second: String,
    pub first_hex: String,
    pub second_hex: String,
    pub delta_e: f64,
    pub minimum: f64,
    pub passes: bool,
}

fn groups_of(brand: &Brand) -> Vec<Vec<&str>> {
    if let Some(cvd) = brand.cvd.as_ref().filter(|c| !c.groups.is_empty()) {
        return cvd
            .groups
            .iter()
            .map(|group| group.iter().map(String::as_str).collect())
            .collect();
    }
    let present: Vec<&str> = DEFAULT_ROLES
        .into_iter()
        .filter(|role| brand.roles.contains_key(*role))
        .collect();
    if present.len() > 1 {
        vec![present]
    } else {
        vec![]
    }
}

/// Every role pair of every group, per theme and simulation (plus normal vision when asked).
#[must_use]
pub fn cvd_rows(brand: &Brand, with_normal: bool) -> Vec<CvdRow> {
    let minimum = brand
        .cvd
        .as_ref()
        .map_or(DEFAULT_MIN_DELTA_E, |cvd| cvd.min_delta_e);
    let normal = with_normal.then_some(None);
    let kinds: Vec<Option<Deficiency>> = normal
        .into_iter()
        .chain(Deficiency::ALL.map(Some))
        .collect();
    let mut rows = Vec::new();
    let mut seen = BTreeSet::new();
    for group in groups_of(brand) {
        for (index, &first) in group.iter().enumerate() {
            for &second in group.iter().skip(index + 1) {
                if first == second || !seen.insert((first.min(second), first.max(second))) {
                    continue;
                }
                for theme in [Theme::Light, Theme::Dark] {
                    let (Some(a), Some(b)) = (
                        role_value(brand, first, theme),
                        role_value(brand, second, theme),
                    ) else {
                        continue;
                    };
                    for &kind in &kinds {
                        let (sa, sb) = kind.map_or((a, b), |k| (a.simulate(k), b.simulate(k)));
                        let found = delta_e(sa, sb);
                        rows.push(CvdRow {
                            theme,
                            simulation: kind.map_or("normal", Deficiency::name),
                            first: first.to_owned(),
                            second: second.to_owned(),
                            first_hex: sa.hex(),
                            second_hex: sb.hex(),
                            delta_e: found,
                            minimum,
                            passes: found >= minimum,
                        });
                    }
                }
            }
        }
    }
    rows
}
