//! QOI pictures ("Quite OK Image Format", <https://qoiformat.org>): lossless, simple and
//! fast to decode, with no dependency. Often about the size of a PNG, and many times
//! faster to load.

use crate::canvas::Canvas;
use crate::color::Rgba;
use crate::image::ImageError;

const MAGIC: &[u8; 4] = b"qoif";
const HEADER: usize = 14;
const END: [u8; 8] = [0, 0, 0, 0, 0, 0, 0, 1];
/// The most pixels a QOI picture may have (as in the reference decoder).
const MAX_PIXELS: u64 = 400_000_000;

const OP_INDEX: u8 = 0x00;
const OP_DIFF: u8 = 0x40;
const OP_LUMA: u8 = 0x80;
const OP_RUN: u8 = 0xC0;
const OP_RGB: u8 = 0xFE;
const OP_RGBA: u8 = 0xFF;
const MASK: u8 = 0xC0;

/// Where a pixel goes in the table of recently seen pixels.
fn slot(p: Rgba) -> usize {
    (usize::from(p.r) * 3 + usize::from(p.g) * 5 + usize::from(p.b) * 7 + usize::from(p.a) * 11)
        % 64
}

impl Canvas {
    /// Decodes a QOI picture (RGB or RGBA); the color space byte is ignored.
    ///
    /// # Errors
    ///
    /// Returns an error if the data is not a valid QOI picture.
    pub fn from_qoi(bytes: &[u8]) -> Result<Self, ImageError> {
        let error = |message: &str| ImageError::Decode(format!("QOI: {message}"));
        if bytes.len() < HEADER || !bytes.starts_with(MAGIC) {
            return Err(error("not a QOI picture"));
        }
        let number = |at: usize| {
            u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
        };
        let (width, height) = (number(4), number(8));
        let channels = bytes[12];
        if channels != 3 && channels != 4 {
            return Err(error("channels must be 3 or 4"));
        }
        let count = u64::from(width) * u64::from(height);
        let data = &bytes[HEADER..];
        // One byte gives at most 62 pixels: never trust the size further than the data.
        if width == 0 || height == 0 || count > MAX_PIXELS || count > data.len() as u64 * 62 {
            return Err(error("the size does not fit the data"));
        }
        let count = usize::try_from(count).map_err(|_| error("too large"))?;

        let mut pixels = Vec::with_capacity(count);
        let mut seen = [Rgba::new(0, 0, 0, 0); 64];
        let mut pixel = Rgba::new(0, 0, 0, 255);
        let mut at = 0;
        let mut next = || -> Result<u8, ImageError> {
            let byte = *data.get(at).ok_or_else(|| error("the data is cut short"))?;
            at += 1;
            Ok(byte)
        };
        while pixels.len() < count {
            let op = next()?;
            let mut run = 1;
            match op {
                OP_RGB => {
                    pixel = Rgba::new(next()?, next()?, next()?, pixel.a);
                }
                OP_RGBA => {
                    pixel = Rgba::new(next()?, next()?, next()?, next()?);
                }
                _ => match op & MASK {
                    OP_INDEX => pixel = seen[usize::from(op)],
                    OP_DIFF => {
                        pixel.r = pixel.r.wrapping_add((op >> 4) & 3).wrapping_sub(2);
                        pixel.g = pixel.g.wrapping_add((op >> 2) & 3).wrapping_sub(2);
                        pixel.b = pixel.b.wrapping_add(op & 3).wrapping_sub(2);
                    }
                    OP_LUMA => {
                        let second = next()?;
                        let dg = (op & 0x3F).wrapping_sub(32);
                        pixel.r = pixel
                            .r
                            .wrapping_add(dg)
                            .wrapping_add(second >> 4)
                            .wrapping_sub(8);
                        pixel.g = pixel.g.wrapping_add(dg);
                        pixel.b = pixel
                            .b
                            .wrapping_add(dg)
                            .wrapping_add(second & 0x0F)
                            .wrapping_sub(8);
                    }
                    _ => run = usize::from(op & 0x3F) + 1,
                },
            }
            seen[slot(pixel)] = pixel;
            let run = run.min(count - pixels.len());
            pixels.extend(std::iter::repeat_n(pixel, run));
        }
        Self::from_pixels(width, height, pixels).ok_or_else(|| error("unexpected pixel data size"))
    }

    /// Encodes the canvas as a QOI picture: RGB when every pixel is opaque, RGBA otherwise.
    ///
    /// # Errors
    ///
    /// Returns an error if the canvas is empty or has more pixels than QOI allows
    /// (400 million).
    pub fn to_qoi(&self) -> Result<Vec<u8>, ImageError> {
        let count = u64::from(self.width()) * u64::from(self.height());
        if count == 0 || count > MAX_PIXELS {
            return Err(ImageError::Decode(
                "QOI: a picture needs 1 to 400 million pixels".to_owned(),
            ));
        }
        let opaque = self.is_opaque();
        let mut out = Vec::with_capacity(HEADER + self.pixels().len() * 2 + END.len());
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&self.width().to_be_bytes());
        out.extend_from_slice(&self.height().to_be_bytes());
        out.push(if opaque { 3 } else { 4 });
        out.push(0); // sRGB with linear alpha.

        let mut seen = [Rgba::new(0, 0, 0, 0); 64];
        let mut previous = Rgba::new(0, 0, 0, 255);
        let mut run: u8 = 0;
        let pixels = self.pixels();
        for (i, &pixel) in pixels.iter().enumerate() {
            if pixel == previous {
                run += 1;
                if run == 62 || i + 1 == pixels.len() {
                    out.push(OP_RUN | (run - 1));
                    run = 0;
                }
                continue;
            }
            if run > 0 {
                out.push(OP_RUN | (run - 1));
                run = 0;
            }
            let index = slot(pixel);
            if seen[index] == pixel {
                // `index` is below 64.
                out.push(OP_INDEX | index.to_le_bytes()[0]);
            } else {
                seen[index] = pixel;
                if pixel.a == previous.a {
                    let dr = pixel.r.wrapping_sub(previous.r).cast_signed();
                    let dg = pixel.g.wrapping_sub(previous.g).cast_signed();
                    let db = pixel.b.wrapping_sub(previous.b).cast_signed();
                    let red_green = dr.wrapping_sub(dg);
                    let blue_green = db.wrapping_sub(dg);
                    let small = |d: i8| (-2..=1).contains(&d);
                    if small(dr) && small(dg) && small(db) {
                        let bias = |d: i8| (d + 2).cast_unsigned();
                        out.push(OP_DIFF | bias(dr) << 4 | bias(dg) << 2 | bias(db));
                    } else if (-32..=31).contains(&dg)
                        && (-8..=7).contains(&red_green)
                        && (-8..=7).contains(&blue_green)
                    {
                        out.push(OP_LUMA | (dg + 32).cast_unsigned());
                        out.push(
                            (red_green + 8).cast_unsigned() << 4 | (blue_green + 8).cast_unsigned(),
                        );
                    } else {
                        out.extend_from_slice(&[OP_RGB, pixel.r, pixel.g, pixel.b]);
                    }
                } else {
                    out.extend_from_slice(&[OP_RGBA, pixel.r, pixel.g, pixel.b, pixel.a]);
                }
            }
            previous = pixel;
        }
        out.extend_from_slice(&END);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(width: u32, height: u32, channels: u8) -> Vec<u8> {
        let mut bytes = MAGIC.to_vec();
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.extend_from_slice(&[channels, 0]);
        bytes
    }

    #[test]
    fn decodes_every_operation() {
        let first = Rgba::new(100, 50, 25, 255);
        let mut bytes = header(8, 1, 4);
        bytes.extend_from_slice(&[
            // (100, 50, 25, 255)
            OP_RGB,
            100,
            50,
            25,
            // r + 1, g + 0, b - 2
            OP_DIFF | 0b11_10_00,
            // g + 10, r + 10 - 3, b + 10 + 2
            OP_LUMA | (10 + 32),
            (8 - 3) << 4 | (8 + 2),
            OP_RGBA,
            1,
            2,
            3,
            4,
            // Three more of the same.
            OP_RUN | 2,
            OP_INDEX | slot(first).to_le_bytes()[0],
        ]);
        bytes.extend_from_slice(&END);
        let canvas = Canvas::from_qoi(&bytes).expect("decodes");
        let last = Rgba::new(1, 2, 3, 4);
        assert_eq!(
            canvas.pixels(),
            [
                first,
                Rgba::new(101, 50, 23, 255),
                Rgba::new(108, 60, 35, 255),
                last,
                last,
                last,
                last,
                first,
            ]
        );
        // The end marker is not required.
        let cut = &bytes[..bytes.len() - END.len()];
        assert_eq!(Canvas::from_qoi(cut).expect("decodes"), canvas);
    }

    #[test]
    fn round_trips() {
        let mut canvas = Canvas::new(70, 9);
        for (i, pixel) in canvas.pixels_mut().iter_mut().enumerate() {
            let i = u32::try_from(i).expect("small");
            let byte = |v: u32| v.to_le_bytes()[0];
            *pixel = match i % 7 {
                // Runs longer than 62, small and larger steps, repeats and alpha.
                0..=2 if i < 200 => Rgba::rgb(10, 20, 30),
                3 => Rgba::rgb(byte(i), byte(i / 2), byte(i / 3)),
                4 => Rgba::new(byte(i * 7), 5, 250, byte(i)),
                5 => Rgba::rgb(byte(i + 1), byte(i + 1), byte(i)),
                _ => Rgba::rgb(10, 20, 30),
            };
        }
        let bytes = canvas.to_qoi().expect("encodes");
        assert_eq!(bytes[12], 4);
        assert!(bytes.ends_with(&END));
        assert_eq!(Canvas::from_qoi(&bytes).expect("decodes"), canvas);

        let opaque = Canvas::filled(300, 2, Rgba::rgb(1, 2, 3));
        let bytes = opaque.to_qoi().expect("encodes");
        assert_eq!(bytes[12], 3);
        // 600 equal pixels: a pixel and runs of 62.
        assert!(bytes.len() < HEADER + 20 + END.len(), "{}", bytes.len());
        assert_eq!(Canvas::from_qoi(&bytes).expect("decodes"), opaque);
    }

    #[test]
    fn broken_data_is_an_error() {
        assert!(Canvas::from_qoi(b"").is_err());
        assert!(Canvas::from_qoi(b"\x89PNG\r\n\x1a\n000000").is_err());
        assert!(Canvas::from_qoi(&header(1, 1, 5)).is_err());
        assert!(Canvas::from_qoi(&header(0, 1, 4)).is_err());
        // A huge size with almost no data.
        let mut huge = header(20_000, 20_000, 4);
        huge.push(OP_RUN | 0x3D);
        assert!(Canvas::from_qoi(&huge).is_err());
        // Cut in the middle of an operation.
        let mut cut = header(2, 1, 3);
        cut.extend_from_slice(&[OP_RGB, 1, 2]);
        assert!(Canvas::from_qoi(&cut).is_err());
        assert!(Canvas::new(0, 0).to_qoi().is_err());
    }
}
