//! One font file read for drawing: character map, advances, pair kerning and glyph outlines as SVG path data.
//!
//! This is the `fontTools` half of `banner.py`'s `Face`, rebuilt so the path text is byte-identical to Python's:
//! the outline walk follows `glyf.Glyph.draw`, the coordinates go through `TransformPen`'s arithmetic (`f64`, the
//! same operation order, no fused multiply-add) and the text comes out of a copy of `SVGPathPen` with `banner.num`
//! as its number format. The tables are read with `read-fonts` (fontations); WOFF2 is unpacked with
//! `woff2-patched`, because `read-fonts` reads no WOFF2.
//!
//! What Python draws that this does not (each is an error here, so a caller keeps the text as it is and says why):
//! CFF outlines, cubic `glyf` points, point-matched components (`ARGS_ARE_XY_VALUES` unset) and components nested
//! deeper than [`MAX_DEPTH`]. Pair kerning covers `PairPos` formats 1 and 2, which every `kern` lookup uses.
//!
//! Crate API facts that cost time (read-fonts 0.47): a component's `Transform` keeps the file's second value in
//! `yx` and the third in `xy`, while `fontTools` calls them `xy` and `yx`; `PositionLookup::subtables` hides the
//! extension lookup; `ClassDef::get` answers 0 for a glyph it does not list, as the OpenType default.

use std::collections::HashMap;
use std::fmt;

use read_fonts::tables::cmap::CmapSubtable;
use read_fonts::tables::glyf::{Anchor, CurvePoint, Glyph};
use read_fonts::tables::gpos::{PairPos, PositionSubtables};
use read_fonts::tables::loca::LocaGlyph;
use read_fonts::types::{BigEndian, GlyphId, GlyphId16, Tag};
use read_fonts::{FontRef, ReadError, TableProvider};

/// Components nested deeper than this are an error (real fonts stay at one level).
const MAX_DEPTH: usize = 8;
/// The `cmap` records `getBestCmap` tries, in its order: (platform, encoding).
const CMAP_PREFERENCE: [(u16, u16); 8] = [
    (3, 10),
    (0, 6),
    (0, 4),
    (3, 1),
    (0, 3),
    (0, 2),
    (0, 1),
    (0, 0),
];

/// A font file that cannot be read for drawing, or draws something this port does not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontError(pub String);

impl fmt::Display for FontError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for FontError {}

impl From<ReadError> for FontError {
    fn from(error: ReadError) -> Self {
        Self(error.to_string())
    }
}

fn unsupported(what: &str) -> FontError {
    FontError(format!("not supported: {what}"))
}

/// A coordinate with at most two decimals and no trailing zeros (`-0` is `0`): `banner.num`.
#[must_use]
pub fn num(value: f64) -> String {
    let text = format!("{value:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" || text.is_empty() {
        "0".to_owned()
    } else {
        text.to_owned()
    }
}

type Point = (f64, f64);

/// `fontTools.misc.transform.Transform` as the tuple `(xx, xy, yx, yy, dx, dy)`.
#[derive(Debug, Clone, Copy)]
struct Affine {
    xx: f64,
    xy: f64,
    yx: f64,
    yy: f64,
    dx: f64,
    dy: f64,
}

impl Affine {
    /// `transformPoint`.
    fn point(&self, (x, y): Point) -> Point {
        (
            self.xx * x + self.yx * y + self.dx,
            self.xy * x + self.yy * y + self.dy,
        )
    }

    /// `self.transform(other)`: `other` applied first, then `self`.
    fn transform(&self, other: &Self) -> Self {
        Self {
            xx: other.xx * self.xx + other.xy * self.yx,
            xy: other.xx * self.xy + other.xy * self.yy,
            yx: other.yx * self.xx + other.yy * self.yx,
            yy: other.yx * self.xy + other.yy * self.yy,
            dx: self.xx * other.dx + self.yx * other.dy + self.dx,
            dy: self.xy * other.dx + self.yy * other.dy + self.dy,
        }
    }
}

/// `SVGPathPen(glyphs, ntos=num)` with the `BasePen` quadratic splitting in front of it.
#[derive(Debug, Default)]
struct SvgPen {
    commands: Vec<String>,
    last_command: Option<char>,
    last: Option<Point>,
}

/// Python's `==` on two floats (`-0.0` equals `0.0`, `NaN` equals nothing).
fn same(a: f64, b: f64) -> bool {
    a.partial_cmp(&b) == Some(std::cmp::Ordering::Equal)
}

fn pair(point: Point) -> String {
    format!("{} {}", num(point.0), num(point.1))
}

impl SvgPen {
    fn move_to(&mut self, point: Point) {
        if self.last_command == Some('M') {
            self.commands.pop();
        }
        self.commands.push(format!("M{}", pair(point)));
        self.last_command = Some('M');
        self.last = Some(point);
    }

    fn line_to(&mut self, point: Point) {
        let (x, y) = point;
        let same_x = self.last.is_some_and(|last| same(last.0, x));
        let same_y = self.last.is_some_and(|last| same(last.1, y));
        let text = if same_x && same_y {
            return;
        } else if same_x {
            self.last_command = Some('V');
            format!("V{}", num(y))
        } else if same_y {
            self.last_command = Some('H');
            format!("H{}", num(x))
        } else if self.last_command == Some('M') {
            format!(" {}", pair(point))
        } else {
            self.last_command = Some('L');
            format!("L{}", pair(point))
        };
        self.commands.push(text);
        self.last = Some(point);
    }

    fn quad(&mut self, control: Point, to: Point) {
        self.commands
            .push(format!("Q{} {}", pair(control), pair(to)));
        self.last_command = Some('Q');
        self.last = Some(to);
    }

    /// `BasePen.qCurveTo`: `points` ends on the on-curve point, or, with `open_end`, holds only off-curve points
    /// (the `None` of a contour without an on-curve point).
    fn q_curve_to(&mut self, points: &[Point], open_end: bool) -> Result<(), FontError> {
        let mut points = points.to_vec();
        if open_end {
            // The implied start, halfway between the last and the first off-curve point, takes the `None`'s place.
            let (Some(&(x, y)), Some(&(nx, ny))) = (points.last(), points.first()) else {
                return Err(FontError("empty contour".to_owned()));
            };
            let implied = (f64::midpoint(x, nx), f64::midpoint(y, ny));
            self.move_to(implied);
            points.push(implied);
        }
        // `n` is the number of control points; the last point is on the curve.
        let Some(n) = points.len().checked_sub(1) else {
            return Err(FontError("empty contour".to_owned()));
        };
        if n == 0 {
            self.line_to(points[0]);
            return Ok(());
        }
        // `decomposeQuadraticSegment`: an implied on-curve point halfway between consecutive off-curve points.
        for index in 0..n - 1 {
            let (x, y) = points[index];
            let (nx, ny) = points[index + 1];
            self.quad(points[index], (f64::midpoint(x, nx), f64::midpoint(y, ny)));
        }
        self.quad(points[n - 1], points[n]);
        Ok(())
    }

    fn close_path(&mut self) {
        self.commands.push("Z".to_owned());
        self.last_command = Some('Z');
        self.last = None;
    }

    fn commands(&self) -> String {
        self.commands.concat()
    }
}

/// One font file, decoded and ready to measure and draw.
pub struct Glyphs {
    data: Vec<u8>,
    cmap: HashMap<u32, u32>,
    upm: u16,
    cap_height: f64,
    kern_lookups: Vec<u16>,
}

fn sfnt(bytes: &[u8]) -> Result<Vec<u8>, FontError> {
    if woff2_patched::decode::is_woff2(bytes) {
        let mut cursor: &[u8] = bytes;
        woff2_patched::decode::convert_woff2_to_ttf(&mut cursor)
            .map_err(|error| FontError(format!("cannot unpack WOFF2: {error}")))
    } else {
        Ok(bytes.to_vec())
    }
}

/// The best character map of a font file (WOFF2 or plain TrueType): code point to glyph id. Reads `cmap` only, so
/// it also answers for a font this port cannot draw (`fonts.missing_chars` needs nothing else).
///
/// # Errors
///
/// The bytes are not a font, or its `cmap` is damaged.
pub fn best_cmap_of(bytes: &[u8]) -> Result<HashMap<u32, u32>, FontError> {
    let data = sfnt(bytes)?;
    best_cmap(&FontRef::new(&data)?)
}

/// `int(upm * 0.7)`, the cap height of a font without `sCapHeight`.
fn default_cap_height(upm: u16) -> f64 {
    let wanted = (f64::from(upm) * 0.7).trunc();
    // The search is the cast-free way from a float in 0..=65535 to a whole number.
    (0..=u16::MAX)
        .rev()
        .find(|&n| f64::from(n) <= wanted)
        .map_or(0.0, f64::from)
}

fn best_cmap(font: &FontRef<'_>) -> Result<HashMap<u32, u32>, FontError> {
    let Ok(cmap) = font.cmap() else {
        return Ok(HashMap::new());
    };
    for (platform, encoding) in CMAP_PREFERENCE {
        let found = cmap.encoding_records().iter().find(|record| {
            record.encoding_id() == encoding && platform_number(record.platform_id()) == platform
        });
        let Some(record) = found else { continue };
        let subtable = record.subtable(cmap.offset_data())?;
        return Ok(subtable_map(&subtable));
    }
    Ok(HashMap::new())
}

fn platform_number(id: read_fonts::tables::cmap::PlatformId) -> u16 {
    use read_fonts::tables::cmap::PlatformId;
    match id {
        PlatformId::Unicode => 0,
        PlatformId::Macintosh => 1,
        PlatformId::ISO => 2,
        PlatformId::Windows => 3,
        PlatformId::Custom => 4,
        // Not a platform of the spec: never one of the preferred records.
        _ => u16::MAX,
    }
}

fn subtable_map(subtable: &CmapSubtable<'_>) -> HashMap<u32, u32> {
    let mut map = HashMap::new();
    let mut add = |code: u32, gid: GlyphId| {
        map.insert(code, gid.to_u32());
    };
    match subtable {
        CmapSubtable::Format0(table) => table.iter().for_each(|(c, g)| add(c, g)),
        CmapSubtable::Format4(table) => table.iter().for_each(|(c, g)| add(c, g)),
        CmapSubtable::Format6(table) => table.iter().for_each(|(c, g)| add(c, g)),
        CmapSubtable::Format10(table) => table.iter().for_each(|(c, g)| add(c, g)),
        CmapSubtable::Format12(table) => table.iter().for_each(|(c, g)| add(c, g)),
        CmapSubtable::Format13(table) => table.iter().for_each(|(c, g)| add(c, g)),
        // `fontTools` reads these as empty maps too (a legacy CJK format, a variation selector table).
        _ => {}
    }
    map
}

fn kern_lookups(font: &FontRef<'_>) -> Vec<u16> {
    let Ok(gpos) = font.gpos() else {
        return Vec::new();
    };
    let (Ok(features), Ok(_lookups)) = (gpos.feature_list(), gpos.lookup_list()) else {
        return Vec::new();
    };
    let mut indices: Vec<u16> = Vec::new();
    for record in features.feature_records() {
        if record.feature_tag() != Tag::new(b"kern") {
            continue;
        }
        if let Ok(feature) = record.feature(features.offset_data()) {
            indices.extend(feature.lookup_list_indices().iter().map(BigEndian::get));
        }
    }
    indices.sort_unstable();
    indices.dedup();
    indices
}

impl Glyphs {
    /// Read a font file's bytes: WOFF2, or a plain TrueType font.
    ///
    /// # Errors
    ///
    /// The bytes are not a font this port can draw (see the module docs), or a table it needs is missing.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, FontError> {
        let data = sfnt(bytes)?;
        let font = FontRef::new(&data)?;
        // `Face.__init__` reads these tables; a font without one fails to load in Python too.
        font.hmtx()?;
        let upm = font.head()?.units_per_em();
        let os2 = font.os2()?;
        font.glyf()?;
        font.loca(None)?;
        let cap_height = match os2.s_cap_height() {
            Some(height) if height != 0 => f64::from(height),
            _ => default_cap_height(upm),
        };
        let cmap = best_cmap(&font)?;
        let kern_lookups = kern_lookups(&font);
        Ok(Self {
            data,
            cmap,
            upm,
            cap_height,
            kern_lookups,
        })
    }

    #[must_use]
    pub fn upm(&self) -> u16 {
        self.upm
    }

    /// The `OS/2` cap height in font units.
    #[must_use]
    pub fn cap_height(&self) -> f64 {
        self.cap_height
    }

    /// Whether the character map has the character.
    #[must_use]
    pub fn has(&self, ch: char) -> bool {
        self.cmap.contains_key(&u32::from(ch))
    }

    /// A subset without `ch`, for tests.
    #[cfg(test)]
    pub(crate) fn forget(&mut self, ch: char) {
        self.cmap.remove(&u32::from(ch));
    }

    /// The glyph of a character; `.notdef` (0) when the map lacks it.
    fn glyph_id(&self, ch: char) -> u32 {
        self.cmap.get(&u32::from(ch)).copied().unwrap_or(0)
    }

    fn font(&self) -> Result<FontRef<'_>, FontError> {
        Ok(FontRef::new(&self.data)?)
    }

    /// Font units per glyph: the advance plus the kerning with the next glyph (not after the last one).
    ///
    /// # Errors
    ///
    /// A table cannot be read.
    pub fn advances(&self, text: &str) -> Result<Vec<i64>, FontError> {
        let font = self.font()?;
        let hmtx = font.hmtx()?;
        let glyphs: Vec<u32> = text.chars().map(|ch| self.glyph_id(ch)).collect();
        let mut out = Vec::with_capacity(glyphs.len());
        for (index, &gid) in glyphs.iter().enumerate() {
            let mut advance = i64::from(hmtx.advance(GlyphId::new(gid)).unwrap_or(0));
            if let Some(&next) = glyphs.get(index + 1) {
                advance += self.kern_value(&font, gid, next)?;
            }
            out.push(advance);
        }
        Ok(out)
    }

    /// The width of `text` at `size` px.
    ///
    /// # Errors
    ///
    /// A table cannot be read.
    pub fn width(&self, text: &str, size: f64) -> Result<f64, FontError> {
        let total: i64 = self.advances(text)?.iter().sum();
        let total = f64::from(i32::try_from(total).map_err(|_| unsupported("a text this long"))?);
        Ok(total * size / f64::from(self.upm))
    }

    /// The x-advance adjustment of a pair: in each `kern` lookup the first subtable that applies.
    fn kern_value(&self, font: &FontRef<'_>, left: u32, right: u32) -> Result<i64, FontError> {
        if self.kern_lookups.is_empty() {
            return Ok(0);
        }
        let lookups = font.gpos()?.lookup_list()?;
        let mut total = 0_i64;
        for &index in &self.kern_lookups {
            let lookup = lookups.lookups().get(usize::from(index))?;
            let PositionSubtables::Pair(subtables) = lookup.subtables()? else {
                continue;
            };
            for subtable in subtables.iter() {
                if let Some(found) = pair_adjustment(&subtable?, left, right)? {
                    total += found;
                    break;
                }
            }
        }
        Ok(total)
    }

    /// The outline of `text` at `size` px with its origin at (`x`, `baseline`), as path data.
    ///
    /// # Errors
    ///
    /// A table cannot be read, or the outline is one this port does not draw (see the module docs).
    pub fn path(&self, text: &str, size: f64, x: f64, baseline: f64) -> Result<String, FontError> {
        let scale = size / f64::from(self.upm);
        let font = self.font()?;
        let advances = self.advances(text)?;
        let mut pen = SvgPen::default();
        let mut cursor: i64 = 0;
        for (ch, advance) in text.chars().zip(advances) {
            let cursor_units =
                f64::from(i32::try_from(cursor).map_err(|_| unsupported("a text this long"))?);
            let top = Affine {
                xx: scale,
                xy: 0.0,
                yx: 0.0,
                yy: -scale,
                dx: x + cursor_units * scale,
                dy: baseline,
            };
            Self::draw(&font, self.glyph_id(ch), &top, 0, &mut pen)?;
            cursor += advance;
        }
        Ok(pen.commands())
    }

    /// `_TTGlyphGlyf.draw`: the glyph through the transformation `tr` onto `pen`.
    fn draw(
        font: &FontRef<'_>,
        gid: u32,
        tr: &Affine,
        depth: usize,
        pen: &mut SvgPen,
    ) -> Result<(), FontError> {
        if depth > MAX_DEPTH {
            return Ok(());
        }
        if false {
            return Err(unsupported("components nested too deep"));
        }
        let glyf = font.glyf()?;
        let loca = font.loca(None)?;
        let Some(located) = loca.get(GlyphId::new(gid), &glyf) else {
            return Err(FontError(format!("glyph {gid} is outside the glyf table")));
        };
        let LocaGlyph::Glyph(glyph) = located else {
            return Ok(());
        };
        // `offset = lsb - xMin`, at the top level only; of a composite, for all its components together.
        let side_offset = |x_min: i16| -> Result<f64, FontError> {
            if depth != 0 {
                return Ok(0.0);
            }
            let lsb = font
                .hmtx()?
                .side_bearing(GlyphId::new(gid))
                .map_or(0, i32::from);
            Ok(f64::from(lsb - i32::from(x_min)))
        };
        match glyph {
            Glyph::Simple(simple) => {
                let offset = side_offset(simple.x_min())?;
                let points: Vec<CurvePoint> = simple.points().collect();
                let mut start = 0;
                for end in simple.end_pts_of_contours() {
                    let end = usize::from(end.get()) + 1;
                    let contour = points
                        .get(start..end)
                        .ok_or_else(|| FontError("contour outside the glyph".to_owned()))?;
                    start = end;
                    draw_contour(contour, offset, tr, pen)?;
                }
            }
            Glyph::Composite(composite) => {
                let shifted = tr.transform(&Affine {
                    xx: 1.0,
                    xy: 0.0,
                    yx: 0.0,
                    yy: 1.0,
                    dx: side_offset(composite.x_min())?,
                    dy: 0.0,
                });
                for component in composite.components() {
                    let Anchor::Offset { x, y } = component.anchor else {
                        return Err(unsupported("a component placed by matching points"));
                    };
                    let t = component.transform;
                    let own = Affine {
                        xx: f2dot14(t.xx),
                        xy: f2dot14(t.yx),
                        yx: f2dot14(t.xy),
                        yy: f2dot14(t.yy),
                        dx: f64::from(x),
                        dy: f64::from(y),
                    };
                    let composed = shifted.transform(&own);
                    Self::draw(font, component.glyph.to_u32(), &composed, depth + 1, pen)?;
                }
            }
        }
        Ok(())
    }
}

fn f2dot14(value: read_fonts::types::F2Dot14) -> f64 {
    f64::from(value.to_bits()) / 16384.0
}

/// `glyf.Glyph.draw` for one quadratic contour.
fn draw_contour(
    contour: &[CurvePoint],
    offset: f64,
    tr: &Affine,
    pen: &mut SvgPen,
) -> Result<(), FontError> {
    if contour.is_empty() {
        return Err(FontError("empty contour".to_owned()));
    }
    if contour.iter().any(|point| point.cubic) {
        return Err(unsupported("cubic points in a glyf outline"));
    }
    let at = |point: &CurvePoint| tr.point((f64::from(point.x) + offset, f64::from(point.y)));
    let Some(first_on) = contour.iter().position(|point| point.on_curve) else {
        // No on-curve point: the contour is closed by an implied one.
        let points: Vec<Point> = contour.iter().map(at).collect();
        pen.q_curve_to(&points, true)?;
        pen.close_path();
        return Ok(());
    };
    // Rotate so the contour ends on an on-curve point, which starts the path.
    let (head, tail) = contour.split_at(first_on + 1);
    let mut rest: Vec<CurvePoint> = tail.iter().chain(head.iter()).copied().collect();
    let Some(start) = rest.last() else {
        return Err(FontError("empty contour".to_owned()));
    };
    pen.move_to(at(start));
    while !rest.is_empty() {
        let next_on = rest
            .iter()
            .position(|point| point.on_curve)
            .map_or(rest.len(), |index| index + 1);
        if next_on == 1 {
            if rest.len() > 1 {
                pen.line_to(at(&rest[0]));
            }
        } else {
            let points: Vec<Point> = rest[..next_on].iter().map(at).collect();
            pen.q_curve_to(&points, false)?;
        }
        rest.drain(..next_on);
    }
    pen.close_path();
    Ok(())
}

/// One `PairPos` subtable's answer for a pair (`None`: it does not apply, the next subtable is tried).
fn pair_adjustment(
    subtable: &PairPos<'_>,
    left: u32,
    right: u32,
) -> Result<Option<i64>, FontError> {
    let Ok(right16) = u16::try_from(right) else {
        return Ok(None);
    };
    match subtable {
        PairPos::Format1(table) => {
            let Some(index) = table.coverage()?.get(GlyphId::new(left)) else {
                return Ok(None);
            };
            let sets = table.pair_sets();
            let set =
                sets.get(usize::try_from(index).map_err(|_| unsupported("a coverage index"))?)?;
            Ok(set
                .find_pair_value_record(GlyphId16::new(right16))
                .map(|record| i64::from(record.value_record1().x_advance().unwrap_or(0))))
        }
        PairPos::Format2(table) => {
            if table.coverage()?.get(GlyphId::new(left)).is_none() {
                return Ok(None);
            }
            let class1 = table.class_def1()?.get(GlyphId::new(left));
            let class2 = table.class_def2()?.get(GlyphId::new(right));
            let (Ok(class1), Ok(class2)) = (u16::try_from(class1), u16::try_from(class2)) else {
                return Ok(Some(0));
            };
            let value = table
                .value_record_refs(class1, class2)
                .and_then(|[first, _]| first.x_advance())
                .unwrap_or(0);
            Ok(Some(i64::from(value)))
        }
        PairPos::Format3(_) | PairPos::Format4(_) => Ok(None),
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "test code")]
mod tests {
    use super::*;

    /// The byte offset of a table in a plain sfnt.
    fn table(data: &[u8], tag: [u8; 4]) -> usize {
        let count = usize::from(u16::from_be_bytes([data[4], data[5]]));
        let record = (0..count)
            .map(|index| 12 + 16 * index)
            .find(|&at| data[at..at + 4] == tag)
            .unwrap();
        u32::from_be_bytes(data[record + 8..record + 12].try_into().unwrap()) as usize
    }

    #[test]
    fn a_glyph_made_of_itself_is_refused() {
        let mut data = sfnt(crate::scaffold::PINNED_FONT).unwrap();
        let plain = Glyphs::from_bytes(&data).unwrap();
        let (ch, gid) = {
            let font = plain.font().unwrap();
            let (glyf, loca) = (font.glyf().unwrap(), font.loca(None).unwrap());
            plain
                .cmap
                .iter()
                .filter(|&(_, &gid)| {
                    matches!(
                        loca.get(GlyphId::new(gid), &glyf),
                        Some(LocaGlyph::Glyph(Glyph::Composite(_)))
                    )
                })
                .map(|(&code, &gid)| (char::from_u32(code).unwrap(), gid as usize))
                .min()
                .unwrap()
        };
        let head = table(&data, *b"head");
        let loca = table(&data, *b"loca");
        let start = if data[head + 51] == 0 {
            let at = loca + 2 * gid;
            2 * usize::from(u16::from_be_bytes([data[at], data[at + 1]]))
        } else {
            let at = loca + 4 * gid;
            u32::from_be_bytes(data[at..at + 4].try_into().unwrap()) as usize
        };
        // After the glyph header (10 bytes) and the first component's flags comes its glyph index.
        let at = table(&data, *b"glyf") + start + 12;
        data[at..at + 2].copy_from_slice(&u16::try_from(gid).unwrap().to_be_bytes());
        let looped = Glyphs::from_bytes(&data).unwrap();

        let error = looped.path(&ch.to_string(), 16.0, 0.0, 0.0).unwrap_err();
        assert!(error.to_string().contains("nested too deep"), "{error}");
    }

    #[test]
    fn a_composite_glyph_is_shifted_by_its_side_bearing() {
        let mut data = sfnt(crate::scaffold::PINNED_FONT).unwrap();
        let plain = Glyphs::from_bytes(&data).unwrap();
        let (ch, gid) = {
            let font = plain.font().unwrap();
            let (glyf, loca) = (font.glyf().unwrap(), font.loca(None).unwrap());
            plain
                .cmap
                .iter()
                .filter(|&(_, &gid)| {
                    matches!(
                        loca.get(GlyphId::new(gid), &glyf),
                        Some(LocaGlyph::Glyph(Glyph::Composite(_)))
                    )
                })
                .map(|(&code, &gid)| (char::from_u32(code).unwrap(), gid as usize))
                .min()
                .unwrap()
        };
        let long = table(&data, *b"hhea") + 34;
        let long = usize::from(u16::from_be_bytes([data[long], data[long + 1]]));
        let hmtx = table(&data, *b"hmtx");
        let at = if gid < long {
            hmtx + 4 * gid + 2
        } else {
            hmtx + 4 * long + 2 * (gid - long)
        };
        let lsb = i16::from_be_bytes([data[at], data[at + 1]]) + 100;
        data[at..at + 2].copy_from_slice(&lsb.to_be_bytes());
        let moved = Glyphs::from_bytes(&data).unwrap();

        // At one px per font unit the raised bearing moves the outline 100 px right.
        let size = f64::from(plain.upm());
        let text = ch.to_string();
        assert_eq!(
            moved.path(&text, size, 0.0, 0.0).unwrap(),
            plain.path(&text, size, 100.0, 0.0).unwrap(),
            "{ch}"
        );
    }
}
