//! PNG and ICO export: the `resvg` crate (0.45.1, the version the golden corpus was made with) in place of the
//! `resvg` binary the Python build shells out to.
//!
//! `render_png` does what `resvg --width W --height H in.svg out.png` does (`resvg-0.45.1/src/main.rs`,
//! `FitTo::Size`): parse with default options and a default size of W x H, scale the tree's integer size to fit
//! W x H (the aspect ratio is kept), render, encode. No fonts are loaded, so a `<text>` element draws nothing,
//! as on a machine without them; the masters are outlined paths.

use std::fmt;

use resvg::tiny_skia::{IntSize, Pixmap, Transform};
use resvg::usvg;

const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

/// What stops a PNG or ICO from being made.
#[derive(Debug)]
pub struct RasterError(pub String);

impl fmt::Display for RasterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RasterError {}

fn fail(what: impl fmt::Display) -> RasterError {
    RasterError(what.to_string())
}

/// Render `svg` as a PNG of at most `width` x `height` px.
///
/// # Errors
///
/// The SVG does not parse, the size is zero or too large to draw, or the PNG cannot be encoded.
pub fn render_png(svg: &str, width: u32, height: u32) -> Result<Vec<u8>, RasterError> {
    let edge = |value: u32| {
        u16::try_from(value)
            .map(f32::from)
            .map_err(|_| fail("size too large"))
    };
    let options = usvg::Options {
        default_size: usvg::Size::from_wh(edge(width)?, edge(height)?)
            .ok_or_else(|| fail("zero size"))?,
        ..usvg::Options::default()
    };
    let tree = usvg::Tree::from_str(svg, &options).map_err(fail)?;
    let tree_size = tree.size().to_int_size();
    let wanted = IntSize::from_wh(width, height).ok_or_else(|| fail("target size is zero"))?;
    let fitted = tree_size.scale_to(wanted);
    let mut pixmap =
        Pixmap::new(fitted.width(), fitted.height()).ok_or_else(|| fail("target size is zero"))?;
    let from = tree_size.to_size();
    let to = fitted.to_size();
    let transform = Transform::from_scale(to.width() / from.width(), to.height() / from.height());
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    pixmap.encode_png().map_err(fail)
}

/// Width and height from a PNG's `IHDR`.
///
/// # Errors
///
/// The data is not a PNG.
pub fn png_size(data: &[u8]) -> Result<(u32, u32), RasterError> {
    let number = |at: usize| {
        data.get(at..at + 4)
            .and_then(|bytes| <[u8; 4]>::try_from(bytes).ok())
            .map(u32::from_be_bytes)
    };
    if data.get(..8) != Some(PNG_SIGNATURE.as_slice()) {
        return Err(fail("not a PNG"));
    }
    match (number(16), number(20)) {
        (Some(width), Some(height)) => Ok((width, height)),
        _ => Err(fail("not a PNG")),
    }
}

/// An `.ico` holding PNG images (supported since Windows Vista and by every browser).
///
/// # Errors
///
/// An image is not a PNG, or the file would be too large for the format.
pub fn make_ico(images: &[&[u8]]) -> Result<Vec<u8>, RasterError> {
    let count = u16::try_from(images.len()).map_err(|_| fail("too many images"))?;
    let mut out = Vec::new();
    out.extend_from_slice(&0_u16.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    let mut offset = 6 + 16 * images.len();
    let mut entries = Vec::new();
    for data in images {
        let (width, height) = png_size(data)?;
        // 256 px and more is written as 0.
        let edge8 = |value: u32| u8::try_from(value).unwrap_or(0);
        entries.push(edge8(width));
        entries.push(edge8(height));
        entries.extend_from_slice(&[0, 0]);
        entries.extend_from_slice(&1_u16.to_le_bytes());
        entries.extend_from_slice(&32_u16.to_le_bytes());
        entries.extend_from_slice(
            &u32::try_from(data.len())
                .map_err(|_| fail("image too large"))?
                .to_le_bytes(),
        );
        entries.extend_from_slice(
            &u32::try_from(offset)
                .map_err(|_| fail("file too large"))?
                .to_le_bytes(),
        );
        offset += data.len();
    }
    out.extend_from_slice(&entries);
    for data in images {
        out.extend_from_slice(data);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::render_png;

    #[test]
    fn text_that_is_not_an_svg_is_refused() {
        assert!(render_png("<svg", 16, 16).is_err());
        assert!(render_png("<html/>", 16, 16).is_err());
    }
}
