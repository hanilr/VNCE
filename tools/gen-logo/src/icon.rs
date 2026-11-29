//! The small icon: a bold white V (for Variation) with a red, a green and a blue pixel, on
//! the logo's dark badge. The full logo's thin lines vanish below 64 pixels, so window
//! title bars and taskbars (16 to 48 pixels) get this instead; it was chosen from three
//! candidates on 2026-11-29.
//!
//! It is drawn in a 32 x 32 design space and sampled 8 x 8 times per pixel, so every size
//! is sharp on its own instead of scaled down from a larger picture.

use vnce_raster::{Canvas, Rgba};

use crate::horse::{BACKGROUND, BLUE, GREEN, RED, WHITE};
use crate::paint::Color;

/// The sizes of the small icon, in pixels.
pub const SIZES: [u32; 4] = [16, 24, 32, 48];

/// The design space's side.
const SPACE: f32 = 32.0;
/// The badge's corner radius.
const CORNER: f32 = 6.5;
/// The V: its outline, clockwise from the top of the left arm.
const V: [(f32, f32); 7] = [
    (6.5, 6.0),
    (12.8, 6.0),
    (16.0, 18.5),
    (19.2, 6.0),
    (25.5, 6.0),
    (18.7, 26.5),
    (13.3, 26.5),
];
/// The three pixels: left, bottom, right (x0, y0, x1, y1).
const PIXELS: [((f32, f32, f32, f32), Color); 3] = [
    ((5.5, 21.5, 9.0, 25.0), RED),
    ((14.2, 27.6, 17.8, 30.0), GREEN),
    ((23.0, 21.5, 26.5, 25.0), BLUE),
];
/// Samples per pixel along each axis.
const SAMPLES: u32 = 8;

/// The color at a point of the design space, `None` outside the badge.
fn color_at(x: f32, y: f32) -> Option<Color> {
    let cx = x.clamp(CORNER, SPACE - CORNER);
    let cy = y.clamp(CORNER, SPACE - CORNER);
    if (x - cx).hypot(y - cy) > CORNER {
        return None;
    }
    if inside(&V, x, y) {
        return Some(WHITE);
    }
    for ((x0, y0, x1, y1), color) in PIXELS {
        if (x0..=x1).contains(&x) && (y0..=y1).contains(&y) {
            return Some(color);
        }
    }
    Some(BACKGROUND)
}

/// Whether a point is inside a polygon (even-odd rule).
fn inside(polygon: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut result = false;
    for (i, &(x1, y1)) in polygon.iter().enumerate() {
        let (x2, y2) = polygon[(i + 1) % polygon.len()];
        if (y1 > y) != (y2 > y) && x < x1 + (y - y1) * (x2 - x1) / (y2 - y1) {
            result = !result;
        }
    }
    result
}

/// The icon at `size` x `size` pixels.
pub fn render(size: u32) -> Canvas {
    let mut canvas = Canvas::new(size, size);
    let scale = SPACE / size as f32;
    let count = (SAMPLES * SAMPLES) as f32;
    for py in 0..size {
        for px in 0..size {
            let (mut r, mut g, mut b, mut covered) = (0.0, 0.0, 0.0, 0.0);
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let x = (px as f32 + (sx as f32 + 0.5) / SAMPLES as f32) * scale;
                    let y = (py as f32 + (sy as f32 + 0.5) / SAMPLES as f32) * scale;
                    if let Some(color) = color_at(x, y) {
                        r += color.r;
                        g += color.g;
                        b += color.b;
                        covered += 1.0;
                    }
                }
            }
            if covered > 0.0 {
                let channel = |v: f32| (v / covered * 255.0).round() as u8;
                let alpha = (covered / count * 255.0).round() as u8;
                canvas.pixel(
                    px as i32,
                    py as i32,
                    Rgba::new(channel(r), channel(g), channel(b), alpha),
                );
            }
        }
    }
    canvas
}

/// A Windows icon file (`.ico`) holding PNG pictures, one per size (each at most 256
/// pixels). Windows Vista and later read PNG pictures in icon files.
pub fn ico(pictures: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let count = u16::try_from(pictures.len()).expect("a few sizes");
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // an icon
    out.extend_from_slice(&count.to_le_bytes());
    let mut offset = 6 + 16 * pictures.len();
    for (size, png) in pictures {
        // 256 is written as 0.
        let side = u8::try_from(*size % 256).expect("at most 256 pixels");
        out.extend_from_slice(&[side, side, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes()); // color planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        out.extend_from_slice(&u32::try_from(png.len()).expect("small").to_le_bytes());
        out.extend_from_slice(&u32::try_from(offset).expect("small").to_le_bytes());
        offset += png.len();
    }
    for (_, png) in pictures {
        out.extend_from_slice(png);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_is_opaque_inside_and_clear_at_the_corners() {
        let icon = render(32);
        assert_eq!(icon.get(0, 0).map(|p| p.a), Some(0));
        assert_eq!(icon.get(16, 2).map(|p| p.a), Some(255));
        // The middle of the left arm of the V is white.
        let white = icon.get(10, 8).expect("inside");
        assert!(white.r > 200 && white.g > 200 && white.b > 200, "{white:?}");
    }

    #[test]
    fn icon_files_list_every_picture() {
        let file = ico(&[(16, vec![1, 2, 3]), (256, vec![4; 5])]);
        assert_eq!(&file[..6], &[0, 0, 1, 0, 2, 0]);
        // The second entry: 256 pixels written as 0, 5 bytes at offset 6 + 32 + 3.
        assert_eq!(&file[22..24], &[0, 0]);
        assert_eq!(&file[30..34], &5u32.to_le_bytes());
        assert_eq!(&file[34..38], &41u32.to_le_bytes());
        assert_eq!(file.len(), 41 + 5);
    }
}
