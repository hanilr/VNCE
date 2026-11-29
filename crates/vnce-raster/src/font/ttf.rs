//! TrueType and OpenType fonts rasterized into a bitmap font (feature `ttf`, with
//! `fontdue`).

// Glyph sizes are at most a few hundred pixels and positions are checked against them
// before they are used as indices.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "glyph sizes and positions are small and checked"
)]

use std::collections::HashMap;

use super::{Font, FontError, Glyph, font_error};

/// Coverage from which a pixel is lit (half of the pixel).
const LIT: u8 = 128;

pub(super) fn rasterize(bytes: &[u8], px: f32) -> Result<Font, FontError> {
    if !(px.is_finite() && (1.0..=512.0).contains(&px)) {
        return Err(font_error(format!("{px} pixels is not a usable size")));
    }
    let file = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default())
        .map_err(|message| font_error(message.to_owned()))?;
    let (ascent, descent) = file
        .horizontal_line_metrics(px)
        .map_or((px * 0.8, -px * 0.2), |m| (m.ascent, m.descent));
    let height = (ascent - descent).ceil().max(1.0) as u32;
    let baseline = ascent.round() as i32;
    // The cell: the advance of `M`, else the most common advance.
    let width = if file.has_glyph('M') {
        file.metrics('M', px).advance_width
    } else {
        let mut advances: HashMap<u32, usize> = HashMap::new();
        for &ch in file.chars().keys() {
            *advances
                .entry(file.metrics(ch, px).advance_width.round() as u32)
                .or_default() += 1;
        }
        advances
            .into_iter()
            .max_by_key(|&(advance, count)| (count, u32::MAX - advance))
            .map_or(px / 2.0, |(advance, _)| advance as f32)
    };
    let width = width.round().max(1.0) as u32;
    let mut glyphs = HashMap::new();
    for &ch in file.chars().keys() {
        if ch.is_control() {
            continue;
        }
        let (metrics, coverage) = file.rasterize(ch, px);
        let wide = metrics.advance_width >= width as f32 * 1.5;
        let glyph_width = if wide { width * 2 } else { width };
        // Centered in its cells, standing on the baseline.
        let left =
            ((glyph_width as f32 - metrics.advance_width) / 2.0).round() as i32 + metrics.xmin;
        let top = baseline - metrics.height as i32 - metrics.ymin;
        let mut pixels = vec![false; (glyph_width * height) as usize];
        for row in 0..metrics.height {
            for column in 0..metrics.width {
                if coverage[row * metrics.width + column] < LIT {
                    continue;
                }
                let (x, y) = (left + column as i32, top + row as i32);
                if (0..glyph_width as i32).contains(&x) && (0..height as i32).contains(&y) {
                    pixels[(y as u32 * glyph_width + x as u32) as usize] = true;
                }
            }
        }
        glyphs.insert(ch, Glyph { wide, pixels });
    }
    Ok(Font::from_glyphs(width, height, glyphs))
}
