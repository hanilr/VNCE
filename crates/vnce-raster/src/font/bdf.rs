//! The Glyph Bitmap Distribution Format (BDF): text files with a header, then every glyph
//! as its encoding, advance, bounding box and rows of hexadecimal bits.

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

/// Fonts larger than this many pixels a side are refused (a broken header must not ask
/// for gigabytes).
const MAX_SIZE: u32 = 512;

/// One glyph as the file gives it.
struct Raw {
    code: Option<u32>,
    advance: Option<i32>,
    /// Width, height and offset of the glyph's bitmap from the origin.
    bbx: (u32, u32, i32, i32),
    rows: Vec<Vec<bool>>,
}

/// The numbers after a keyword.
fn numbers<const N: usize>(
    words: std::str::SplitWhitespace<'_>,
    line: usize,
) -> Result<[i32; N], FontError> {
    let values: Vec<i32> = words
        .take(N)
        .map(str::parse)
        .collect::<Result<_, _>>()
        .map_err(|_| font_error(format!("line {line}: expected {N} numbers")))?;
    values
        .try_into()
        .map_err(|_| font_error(format!("line {line}: expected {N} numbers")))
}

/// A width or height of the file as a size within [`MAX_SIZE`].
fn size(value: i32, line: usize) -> Result<u32, FontError> {
    u32::try_from(value)
        .ok()
        .filter(|&v| v <= MAX_SIZE)
        .ok_or_else(|| font_error(format!("line {line}: size {value} out of range")))
}

/// Reads the glyph after a `STARTCHAR` line, up to its `ENDCHAR`.
fn read_char<'a>(
    lines: &mut impl Iterator<Item = (usize, &'a str)>,
    start: usize,
) -> Result<Raw, FontError> {
    let mut raw = Raw {
        code: None,
        advance: None,
        bbx: (0, 0, 0, 0),
        rows: Vec::new(),
    };
    while let Some((n, line)) = lines.next() {
        let mut words = line.split_whitespace();
        match words.next() {
            Some("ENCODING") => {
                let [code] = numbers::<1>(words, n)?;
                raw.code = u32::try_from(code).ok();
            }
            Some("DWIDTH") => raw.advance = Some(numbers::<1>(words, n)?[0]),
            Some("BBX") => {
                let [w, h, x, y] = numbers::<4>(words, n)?;
                raw.bbx = (size(w, n)?, size(h, n)?, x, y);
            }
            Some("BITMAP") => {
                let (width, height, _, _) = raw.bbx;
                for _ in 0..height {
                    let Some((n, hex)) = lines.next() else {
                        break;
                    };
                    raw.rows.push(bits(hex, width, n)?);
                }
            }
            Some("ENDCHAR") => return Ok(raw),
            _ => {}
        }
    }
    Err(font_error(format!(
        "line {start}: the glyph has no ENDCHAR"
    )))
}

/// The first `width` bits of a row of hexadecimal digits, the highest bit first.
fn bits(hex: &str, width: u32, line: usize) -> Result<Vec<bool>, FontError> {
    let mut out = Vec::with_capacity(width as usize);
    for digit in hex.trim().chars() {
        let value = digit
            .to_digit(16)
            .ok_or_else(|| font_error(format!("line {line}: {digit:?} is not hexadecimal")))?;
        out.extend((0..4).rev().map(|bit| value & (1 << bit) != 0));
    }
    out.resize(width as usize, false);
    Ok(out)
}

pub(super) fn parse(text: &str) -> Result<Font, FontError> {
    let mut lines = text.lines().enumerate().map(|(i, l)| (i + 1, l.trim()));
    let mut started = false;
    let mut bounds = None;
    let mut raws = Vec::new();
    while let Some((n, line)) = lines.next() {
        let mut words = line.split_whitespace();
        match words.next() {
            Some("STARTFONT") => started = true,
            Some("FONTBOUNDINGBOX") => {
                let [w, h, x, y] = numbers::<4>(words, n)?;
                bounds = Some((size(w, n)?, size(h, n)?, x, y));
            }
            Some("STARTCHAR") => raws.push(read_char(&mut lines, n)?),
            Some("ENDFONT") => break,
            _ => {}
        }
    }
    if !started {
        return Err(font_error("not a BDF font (no STARTFONT line)"));
    }
    let (box_width, height, box_x, box_y) =
        bounds.ok_or_else(|| font_error("the font has no FONTBOUNDINGBOX"))?;
    // The cell is as wide as most glyphs advance (a font with wide glyphs has a bounding
    // box as wide as those).
    let mut advances: HashMap<i32, usize> = HashMap::new();
    for advance in raws.iter().filter_map(|r| r.advance).filter(|&a| a > 0) {
        *advances.entry(advance).or_default() += 1;
    }
    let width = advances
        .into_iter()
        .max_by_key(|&(advance, count)| (count, -advance))
        .and_then(|(advance, _)| u32::try_from(advance).ok())
        .unwrap_or(box_width)
        .max(1);
    // Rows from the top of the cell to the baseline.
    let ascent = i64::from(height) + i64::from(box_y);
    let mut glyphs = HashMap::new();
    for raw in raws {
        let Some(ch) = raw.code.and_then(char::from_u32) else {
            continue;
        };
        let advance = raw.advance.unwrap_or(0);
        let wide = i64::from(advance) * 2 >= i64::from(width) * 3;
        let glyph_width = if wide { width * 2 } else { width };
        let mut pixels = vec![false; (glyph_width * height) as usize];
        let (w, h, x, y) = raw.bbx;
        let left = i64::from(x) - i64::from(box_x);
        let top = ascent - (i64::from(y) + i64::from(h));
        for (row, bits) in raw.rows.iter().enumerate() {
            for (column, &on) in bits.iter().enumerate().take(w as usize) {
                let (px, py) = (left + column as i64, top + row as i64);
                if on
                    && (0..i64::from(glyph_width)).contains(&px)
                    && (0..i64::from(height)).contains(&py)
                {
                    pixels[(py * i64::from(glyph_width) + px) as usize] = true;
                }
            }
        }
        glyphs.insert(ch, Glyph { wide, pixels });
    }
    Ok(Font::from_glyphs(width, height, glyphs))
}
