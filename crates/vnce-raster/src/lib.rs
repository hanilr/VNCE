//! # `vnce_raster`
//!
//! Pixel graphics for the Variation CLI Engine:
//!
//! - [`Rgba`] pixels and [`BlendMode`]s.
//! - [`Canvas`]: a pixel buffer with clipping and drawing primitives (lines, anti-aliased
//!   lines, rectangles, circles, triangles with gradients, sprite blitting).
//! - [`Font`]: bitmap text on a canvas, with a built-in 5×7 font ([`Canvas::text`]).
//! - [`PixelMode`]s: converting a canvas into terminal cells (half blocks, quadrants,
//!   sextants, octants, Braille or ASCII) with [`Canvas::render`].
//! - [`protocol`]: encoders for terminal graphics protocols (Kitty, Sixel, iTerm2).
//! - PNG loading with `Canvas::from_png` / `Canvas::load_png` (feature `png`, enabled by
//!   default).
//! - QOI pictures with [`Canvas::from_qoi`] / [`Canvas::to_qoi`] (no feature needed).
//!
//! All drawing functions take signed coordinates; anything outside the canvas or the clip
//! rectangle is ignored, so shapes can safely be partly or completely off-screen.
//!
//! Games usually use it through the [`vnce`](https://docs.rs/vnce) crate, as `vnce::raster`.
//!
//! This crate is part of the **Variation** ecosystem.

// docs.rs shows which feature each item needs.
#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod canvas;
pub mod color;
mod draw;
pub mod font;
pub mod image;
pub mod mode;
pub mod protocol;
mod qoi;

pub use canvas::{BlitOptions, Canvas, ParseScaleQualityError, PixelRect, ScaleQuality};
pub use color::{BlendMode, Rgba};
#[cfg(feature = "ttf")]
pub use font::ttf::{FontData, GlyphBitmap, LineMetrics, TtfFace};
pub use font::{Font, FontError};
pub use image::ImageError;
pub use mode::{ParsePixelModeError, PixelMode, Quality, RenderOptions, block_pattern};
