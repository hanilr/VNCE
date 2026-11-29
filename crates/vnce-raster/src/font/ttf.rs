//! TrueType and OpenType fonts rasterized into a bitmap font (feature `ttf`, with
//! `skrifa` for the font data and `ab_glyph_rasterizer` for the coverage of outlines;
//! until the move to maintained crates in 0.3.2 this was `fontdue`).
//!
//! [`TtfFace`] is the font itself, usable on its own: characters to glyphs, metrics and
//! glyph pictures at any pixel size. The native window draws its text with it.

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
use std::fmt;
use std::sync::Arc;

use ab_glyph_rasterizer::{Rasterizer, point};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};

use super::{Font, FontError, Glyph, font_error};

/// Coverage from which a pixel is lit (half of the pixel).
const LIT: u8 = 128;

/// The bytes of a font file, shared.
pub type FontData = Arc<dyn AsRef<[u8]> + Send + Sync>;

/// A TrueType or OpenType face (feature `ttf`): one font of a `.ttf` / `.otf` file, or of
/// a `.ttc` / `.otc` collection. Cloning is cheap: the bytes are shared.
///
/// ```
/// use vnce_raster::TtfFace;
///
/// # let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"),
/// #     "/../vnce-window/fonts/JetBrainsMono-Regular.ttf")).unwrap();
/// let face = TtfFace::new(bytes, 0)?;
/// let glyph = face.glyph_index('A').expect("the font has A");
/// let picture = face.rasterize(glyph, 32.0);
/// assert!(picture.width > 0 && picture.coverage.iter().any(|&c| c > 200));
/// # Ok::<(), vnce_raster::FontError>(())
/// ```
#[derive(Clone)]
pub struct TtfFace {
    data: FontData,
    index: u32,
    units_per_em: u16,
}

impl fmt::Debug for TtfFace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TtfFace")
            .field("bytes", &self.bytes().len())
            .field("index", &self.index)
            .field("units_per_em", &self.units_per_em)
            .finish_non_exhaustive()
    }
}

/// A glyph's coverage at one size: `width` × `height` values (0 = empty, 255 = covered),
/// row by row from the top, and where it sits, in pixels.
#[derive(Debug, Clone, PartialEq, Default)]
#[non_exhaustive]
pub struct GlyphBitmap {
    /// Width of the picture.
    pub width: u32,
    /// Height of the picture.
    pub height: u32,
    /// From the pen position to the picture's left edge (negative: left of the pen).
    pub left: i32,
    /// From the baseline up to the picture's bottom edge (negative: below the baseline).
    pub bottom: i32,
    /// How far the pen moves after the glyph.
    pub advance: f32,
    /// The coverage of every pixel.
    pub coverage: Vec<u8>,
}

/// The vertical metrics of a font at one size, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[non_exhaustive]
pub struct LineMetrics {
    /// From the baseline up to the top of the line.
    pub ascent: f32,
    /// From the baseline down to the bottom of the line (negative).
    pub descent: f32,
    /// Extra space the font asks for between lines.
    pub line_gap: f32,
}

/// Collects an outline's path, flipped so that y grows downwards, and its bounds.
struct Path {
    commands: Vec<Command>,
    min: (f32, f32),
    max: (f32, f32),
    start: (f32, f32),
    at: (f32, f32),
}

enum Command {
    Line((f32, f32), (f32, f32)),
    Quad((f32, f32), (f32, f32), (f32, f32)),
    Cubic((f32, f32), (f32, f32), (f32, f32), (f32, f32)),
}

impl Path {
    fn new() -> Self {
        Self {
            commands: Vec::new(),
            min: (f32::INFINITY, f32::INFINITY),
            max: (f32::NEG_INFINITY, f32::NEG_INFINITY),
            start: (0.0, 0.0),
            at: (0.0, 0.0),
        }
    }

    fn see(&mut self, (x, y): (f32, f32)) {
        self.min = (self.min.0.min(x), self.min.1.min(y));
        self.max = (self.max.0.max(x), self.max.1.max(y));
    }
}

impl OutlinePen for Path {
    fn move_to(&mut self, x: f32, y: f32) {
        self.close();
        self.start = (x, -y);
        self.at = (x, -y);
        self.see((x, -y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let to = (x, -y);
        self.commands.push(Command::Line(self.at, to));
        self.see(to);
        self.at = to;
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let (control, to) = ((cx, -cy), (x, -y));
        self.commands.push(Command::Quad(self.at, control, to));
        self.see(control);
        self.see(to);
        self.at = to;
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let (c0, c1, to) = ((cx0, -cy0), (cx1, -cy1), (x, -y));
        self.commands.push(Command::Cubic(self.at, c0, c1, to));
        self.see(c0);
        self.see(c1);
        self.see(to);
        self.at = to;
    }

    fn close(&mut self) {
        if self.at != self.start {
            self.commands.push(Command::Line(self.at, self.start));
            self.at = self.start;
        }
    }
}

impl TtfFace {
    /// The face `index` (0 for a single font) of the font file `data`.
    ///
    /// # Errors
    ///
    /// Returns [`FontError`] when the data is not a TrueType / OpenType font or has no
    /// face `index`.
    pub fn new(data: impl Into<Vec<u8>>, index: u32) -> Result<Self, FontError> {
        Self::shared(Arc::new(data.into()), index)
    }

    /// Like [`TtfFace::new`], with bytes already shared (for example kept elsewhere too).
    ///
    /// # Errors
    ///
    /// Returns [`FontError`] when the data is not a font or has no face `index`.
    pub fn shared(data: FontData, index: u32) -> Result<Self, FontError> {
        let font = FontRef::from_index((*data).as_ref(), index)
            .map_err(|error| font_error(format!("not a TrueType / OpenType font: {error}")))?;
        let units_per_em = font
            .metrics(Size::unscaled(), LocationRef::default())
            .units_per_em;
        Ok(Self {
            data,
            index,
            units_per_em: units_per_em.max(1),
        })
    }

    fn font(&self) -> FontRef<'_> {
        // Checked in `shared`; the bytes do not change.
        FontRef::from_index(self.bytes(), self.index).expect("checked when the face was made")
    }

    /// The bytes of the font file.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        (*self.data).as_ref()
    }

    /// The bytes of the font file, shared (for a text shaper).
    #[must_use]
    pub fn data(&self) -> FontData {
        Arc::clone(&self.data)
    }

    /// The face's index in its file.
    #[must_use]
    pub fn index(&self) -> u32 {
        self.index
    }

    /// Font units per em (positions from a shaper are in these units).
    #[must_use]
    pub fn units_per_em(&self) -> u16 {
        self.units_per_em
    }

    /// The glyph of `ch`, or `None` if the font does not have it.
    #[must_use]
    pub fn glyph_index(&self, ch: char) -> Option<u32> {
        self.font()
            .charmap()
            .map(ch)
            .map(GlyphId::to_u32)
            .filter(|&glyph| glyph != 0)
    }

    /// Whether the font has a glyph for `ch`.
    #[must_use]
    pub fn has_glyph(&self, ch: char) -> bool {
        self.glyph_index(ch).is_some()
    }

    /// Every character the font has a glyph for, with its glyph.
    #[must_use]
    pub fn chars(&self) -> Vec<(char, u32)> {
        self.font()
            .charmap()
            .mappings()
            .filter(|&(_, glyph)| glyph.to_u32() != 0)
            .filter_map(|(code, glyph)| char::from_u32(code).map(|ch| (ch, glyph.to_u32())))
            .collect()
    }

    /// Whether the font has outlines this crate can draw (TrueType or CFF), rather than
    /// only color bitmaps.
    #[must_use]
    pub fn has_outlines(&self) -> bool {
        self.font().outline_glyphs().format().is_some()
    }

    /// The line's ascent, descent and gap at `px` pixels per em.
    #[must_use]
    pub fn line_metrics(&self, px: f32) -> LineMetrics {
        let metrics = self.font().metrics(Size::new(px), LocationRef::default());
        LineMetrics {
            ascent: metrics.ascent,
            descent: metrics.descent,
            line_gap: metrics.leading,
        }
    }

    /// How far the pen moves after `glyph` at `px` pixels per em.
    #[must_use]
    pub fn advance(&self, glyph: u32, px: f32) -> f32 {
        self.font()
            .glyph_metrics(Size::new(px), LocationRef::default())
            .advance_width(GlyphId::new(glyph))
            .unwrap_or(0.0)
    }

    /// The coverage of `glyph` at `px` pixels per em (empty for a glyph without an
    /// outline, such as a space).
    #[must_use]
    pub fn rasterize(&self, glyph: u32, px: f32) -> GlyphBitmap {
        let font = self.font();
        let advance = self.advance(glyph, px);
        let empty = GlyphBitmap {
            advance,
            ..GlyphBitmap::default()
        };
        let Some(outline) = font.outline_glyphs().get(GlyphId::new(glyph)) else {
            return empty;
        };
        let mut path = Path::new();
        let settings = DrawSettings::unhinted(Size::new(px), LocationRef::default());
        if outline.draw(settings, &mut path).is_err() {
            return empty;
        }
        path.close();
        if path.commands.is_empty() || !path.min.0.is_finite() || !path.max.0.is_finite() {
            return empty;
        }
        let left = path.min.0.floor();
        let top = path.min.1.floor();
        let width = (path.max.0.ceil() - left).max(1.0);
        let height = (path.max.1.ceil() - top).max(1.0);
        if width > 4096.0 || height > 4096.0 {
            return empty;
        }
        let (width, height) = (width as u32, height as u32);
        let mut rasterizer = Rasterizer::new(width as usize, height as usize);
        let p = |(x, y): (f32, f32)| point(x - left, y - top);
        for command in &path.commands {
            match *command {
                Command::Line(a, b) => rasterizer.draw_line(p(a), p(b)),
                Command::Quad(a, c, b) => rasterizer.draw_quad(p(a), p(c), p(b)),
                Command::Cubic(a, c0, c1, b) => rasterizer.draw_cubic(p(a), p(c0), p(c1), p(b)),
            }
        }
        let mut coverage = vec![0; (width * height) as usize];
        rasterizer.for_each_pixel(|index, alpha| {
            coverage[index] = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        });
        GlyphBitmap {
            width,
            height,
            left: left as i32,
            bottom: -(top as i32) - height as i32,
            advance,
            coverage,
        }
    }
}

pub(super) fn rasterize(bytes: &[u8], px: f32) -> Result<Font, FontError> {
    if !(px.is_finite() && (1.0..=512.0).contains(&px)) {
        return Err(font_error(format!("{px} pixels is not a usable size")));
    }
    let face = TtfFace::new(bytes, 0)?;
    let line = face.line_metrics(px);
    let (ascent, descent) = (line.ascent, line.descent);
    let (ascent, descent) = if ascent > descent {
        (ascent, descent)
    } else {
        (px * 0.8, -px * 0.2)
    };
    let height = (ascent - descent).ceil().max(1.0) as u32;
    let baseline = ascent.round() as i32;
    let chars = face.chars();
    // The cell: the advance of `M`, else the most common advance.
    let width = if let Some(m) = face.glyph_index('M') {
        face.advance(m, px)
    } else {
        let mut advances: HashMap<u32, usize> = HashMap::new();
        for &(_, glyph) in &chars {
            *advances
                .entry(face.advance(glyph, px).round() as u32)
                .or_default() += 1;
        }
        advances
            .into_iter()
            .max_by_key(|&(advance, count)| (count, u32::MAX - advance))
            .map_or(px / 2.0, |(advance, _)| advance as f32)
    };
    let width = width.round().max(1.0) as u32;
    let mut glyphs = HashMap::new();
    for (ch, glyph) in chars {
        if ch.is_control() {
            continue;
        }
        let bitmap = face.rasterize(glyph, px);
        let wide = bitmap.advance >= width as f32 * 1.5;
        let glyph_width = if wide { width * 2 } else { width };
        // Centered in its cells, standing on the baseline.
        let left = ((glyph_width as f32 - bitmap.advance) / 2.0).round() as i32 + bitmap.left;
        let top = baseline - bitmap.height as i32 - bitmap.bottom;
        let mut pixels = vec![false; (glyph_width * height) as usize];
        for row in 0..bitmap.height {
            for column in 0..bitmap.width {
                if bitmap.coverage[(row * bitmap.width + column) as usize] < LIT {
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

#[cfg(test)]
mod tests {
    use super::*;

    const BUNDLED: &[u8] = include_bytes!("../../../vnce-window/fonts/JetBrainsMono-Regular.ttf");

    #[test]
    fn glyphs_are_drawn_on_the_baseline() {
        let face = TtfFace::new(BUNDLED, 0).expect("a valid font");
        assert!(face.units_per_em() >= 1000);
        assert!(face.has_outlines());
        let line = face.line_metrics(20.0);
        assert!(line.ascent > 10.0 && line.descent < 0.0, "{line:?}");
        // `H` stands on the baseline and is as tall as the capitals.
        let h = face.rasterize(face.glyph_index('H').unwrap(), 20.0);
        assert_eq!(h.bottom, 0, "{h:?}");
        assert!((12..=16).contains(&h.height), "{}", h.height);
        assert!(h.left >= 0 && h.width < 12);
        assert!(h.advance > 10.0 && h.advance < 14.0, "{}", h.advance);
        // Its stems are solid, the middle of its top row empty.
        let at = |x: u32, y: u32| h.coverage[(y * h.width + x) as usize];
        assert!(at(0, 1) > 200 || at(1, 1) > 200);
        assert!(at(h.width / 2, 1) < 60);
        // `g` goes below the baseline; a space has no picture but an advance.
        let g = face.rasterize(face.glyph_index('g').unwrap(), 20.0);
        assert!(g.bottom < 0);
        let space = face.rasterize(face.glyph_index(' ').unwrap(), 20.0);
        assert_eq!((space.width, space.height), (0, 0));
        assert!(space.advance > 10.0);
        assert!(face.glyph_index('\u{10FFFD}').is_none());
        assert!(face.chars().len() > 500);
    }

    #[test]
    fn broken_data_is_an_error() {
        assert!(TtfFace::new(b"not a font".as_slice(), 0).is_err());
        assert!(TtfFace::new(BUNDLED, 3).is_err(), "no face 3");
    }
}
