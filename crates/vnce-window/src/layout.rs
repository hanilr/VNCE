//! Rows with right-to-left or complex text, laid out for drawing: the cells keep their
//! logical order in the buffer (as terminals expect), and the window shows them in visual
//! order with the Unicode Bidirectional Algorithm, shaping runs of Arabic, Hebrew, Indic,
//! Thai and similar scripts into one picture over their cells.
//!
//! A row is first cut into segments at box drawing, blocks and braille (borders and
//! pixel graphics stay where they are), at gaps of two or more blank cells (the padding
//! of widgets and the empty rest of a row) and where the style changes; only segments
//! with such text are reordered, each on its own, so right-to-left text stays within
//! the cells it was written to.

use unicode_bidi::{BidiClass, BidiInfo, bidi_class};
use vnce_core::Cell;

/// Whether `c` is in a script whose letters join, reorder or carry placed marks, so it is
/// drawn shaped (Hebrew, Arabic, Syriac, Thaana, N'Ko, the Indic scripts, Thai, Lao,
/// Tibetan, Myanmar, Khmer, Mongolian and the Arabic and Hebrew presentation forms).
pub fn is_complex(c: char) -> bool {
    matches!(
        u32::from(c),
        0x0590..=0x08FF
            | 0x0900..=0x0DFF
            | 0x0E00..=0x0FFF
            | 0x1000..=0x109F
            | 0x1780..=0x18AF
            | 0xA8E0..=0xA8FF
            | 0xFB1D..=0xFDFF
            | 0xFE70..=0xFEFF
    )
}

/// Whether `symbol` needs this layout: a complex script, or a right-to-left character.
pub fn needs_layout(symbol: &str) -> bool {
    // Every right-to-left and complex character is at U+0590 or later, so most symbols
    // are answered without looking anything up: in UTF-8 those characters start with a
    // byte of 0xD6 or more.
    if symbol.bytes().all(|b| b < 0xD6) {
        return false;
    }
    symbol.chars().any(|c| {
        c >= '\u{590}'
            && (is_complex(c)
                || matches!(bidi_class(c), BidiClass::R | BidiClass::AL | BidiClass::AN))
    })
}

/// Box drawing, blocks, braille and the pixel-mode symbols: they cut a row into segments.
fn is_separator(symbol: &str) -> bool {
    symbol.chars().next().is_some_and(|c| {
        matches!(
            u32::from(c),
            0x2500..=0x259F | 0x2800..=0x28FF | 0x1CD00..=0x1CDFF | 0x1FB00..=0x1FBFF
        )
    })
}

/// Where a cell goes in the window.
#[derive(Debug, Clone, PartialEq)]
pub enum Placed<'a> {
    /// The cell drawn by itself at column `x`.
    Cell { x: u16, cell: &'a Cell },
    /// The text of several cells shaped as one picture over `columns` cells from `x`,
    /// right to left when `rtl`, in the style of `cell`.
    Run {
        x: u16,
        columns: u16,
        text: String,
        rtl: bool,
        cell: &'a Cell,
    },
}

/// The cells of a row, `(column, cell)` without continuation cells, laid out in visual
/// order.
pub fn lay_out_row<'a>(cells: &[(u16, &'a Cell)]) -> Vec<Placed<'a>> {
    let blank = |i: usize| cells.get(i).is_some_and(|(_, cell)| cell.symbol() == " ");
    // Blank cells next to another blank cell: a gap between segments.
    let gap: Vec<bool> = (0..cells.len())
        .map(|i| blank(i) && ((i > 0 && blank(i - 1)) || blank(i + 1)))
        .collect();
    let separates = |i: usize| gap[i] || is_separator(cells[i].1.symbol());
    let mut out = Vec::with_capacity(cells.len());
    let mut start = 0;
    while start < cells.len() {
        let first = cells[start].1;
        if separates(start) {
            out.push(Placed::Cell {
                x: cells[start].0,
                cell: first,
            });
            start += 1;
            continue;
        }
        let same_style = |cell: &Cell| {
            (cell.fg, cell.bg, cell.modifiers) == (first.fg, first.bg, first.modifiers)
        };
        let end = (start..cells.len())
            .take_while(|&i| !separates(i) && same_style(cells[i].1))
            .last()
            .map_or(start + 1, |last| last + 1);
        lay_out_segment(&cells[start..end], &mut out);
        start = end;
    }
    out
}

fn width(cell: &Cell) -> u16 {
    cell.width().clamp(1, 2) as u16
}

/// One segment of a row (one style, no separators).
fn lay_out_segment<'a>(cells: &[(u16, &'a Cell)], out: &mut Vec<Placed<'a>>) {
    if !cells.iter().any(|(_, cell)| needs_layout(cell.symbol())) {
        out.extend(cells.iter().map(|&(x, cell)| Placed::Cell { x, cell }));
        return;
    }
    let mut text = String::new();
    let mut starts = Vec::with_capacity(cells.len());
    for (_, cell) in cells {
        starts.push(text.len());
        text.push_str(cell.symbol());
    }
    let bidi = BidiInfo::new(&text, None);
    let mut x = cells[0].0;
    for paragraph in &bidi.paragraphs {
        let (levels, runs) = bidi.visual_runs(paragraph, paragraph.range.clone());
        for run in runs {
            let indices: Vec<usize> = (0..cells.len())
                .filter(|&i| run.contains(&starts[i]))
                .collect();
            if indices.is_empty() {
                continue;
            }
            if levels[run.start].is_rtl() {
                x = push_run(cells, &indices, true, x, out);
            } else {
                x = lay_out_ltr(cells, &indices, x, out);
            }
        }
    }
}

/// Cells `indices` (in logical order) as one shaped run from column `x`; returns the
/// column after it.
fn push_run<'a>(
    cells: &[(u16, &'a Cell)],
    indices: &[usize],
    rtl: bool,
    x: u16,
    out: &mut Vec<Placed<'a>>,
) -> u16 {
    let columns = indices.iter().map(|&i| width(cells[i].1)).sum();
    let text = indices.iter().map(|&i| cells[i].1.symbol()).collect();
    out.push(Placed::Run {
        x,
        columns,
        text,
        rtl,
        cell: cells[indices[0]].1,
    });
    x + columns
}

/// A left-to-right run: complex text (with single spaces between its words) is shaped,
/// the rest stays one cell at a time.
fn lay_out_ltr<'a>(
    cells: &[(u16, &'a Cell)],
    indices: &[usize],
    mut x: u16,
    out: &mut Vec<Placed<'a>>,
) -> u16 {
    let complex: Vec<bool> = indices
        .iter()
        .map(|&i| cells[i].1.symbol().chars().any(is_complex))
        .collect();
    let joins = |k: usize| {
        complex[k]
            || (cells[indices[k]].1.symbol() == " "
                && k > 0
                && complex[k - 1]
                && complex.get(k + 1).copied().unwrap_or(false))
    };
    let mut k = 0;
    while k < indices.len() {
        if joins(k) {
            let end = (k..indices.len()).take_while(|&j| joins(j)).count() + k;
            x = push_run(cells, &indices[k..end], false, x, out);
            k = end;
        } else {
            let cell = cells[indices[k]].1;
            out.push(Placed::Cell { x, cell });
            x += width(cell);
            k += 1;
        }
    }
    x
}

#[cfg(test)]
mod tests {
    use vnce_core::{Buffer, Size, Style};

    use super::*;

    /// The row of `text` written at column 0, laid out.
    fn lay_out(text: &str) -> Vec<String> {
        let mut buffer = Buffer::empty(Size::new(40, 1));
        let used = buffer.set_string(0, 0, text, Style::new());
        let cells: Vec<(u16, &Cell)> = (0..used)
            .filter_map(|x| buffer.cell(x, 0).map(|c| (x, c)))
            .filter(|(_, c)| !c.is_continuation())
            .collect();
        lay_out_row(&cells)
            .into_iter()
            .map(|placed| match placed {
                Placed::Cell { x, cell } => format!("{x}:{}", cell.symbol()),
                Placed::Run {
                    x,
                    columns,
                    text,
                    rtl,
                    ..
                } => format!("{x}+{columns}{}:{text}", if rtl { "<" } else { ">" }),
            })
            .collect()
    }

    #[test]
    fn plain_rows_stay_cell_by_cell() {
        assert_eq!(lay_out("ab"), ["0:a", "1:b"]);
        assert!(!needs_layout("Ünlü 日本"));
        assert!(needs_layout("ש") && needs_layout("م") && needs_layout("क"));
    }

    #[test]
    fn right_to_left_words_are_one_run_in_visual_place() {
        // "ab " then two Hebrew words: the Hebrew is one run over its cells, logical text.
        assert_eq!(
            lay_out("ab שלום עולם"),
            ["0:a", "1:b", "2: ", "3+9<:שלום עולם"]
        );
        // Hebrew first: the paragraph is right to left, so the Latin word goes to the left
        // and the space after the Hebrew word belongs to the right-to-left run.
        assert_eq!(lay_out("שלום ab"), ["0:a", "1:b", "2+5<:שלום "]);
    }

    #[test]
    fn right_to_left_text_stays_within_its_cells() {
        // The rest of the row is blank: the Hebrew is not moved to the right edge.
        assert_eq!(
            lay_out("שלום עולם  x"),
            ["0+9<:שלום עולם", "9: ", "10: ", "11:x"]
        );
    }

    #[test]
    fn borders_stay_in_place() {
        assert_eq!(
            lay_out("│שלום│ab│"),
            ["0:│", "1+4<:שלום", "5:│", "6:a", "7:b", "8:│"]
        );
    }

    #[test]
    fn complex_left_to_right_words_are_shaped_latin_stays() {
        assert_eq!(
            lay_out("hi नमस्ते दुनिया!"),
            ["0:h", "1:i", "2: ", "3+10>:नमस्ते दुनिया", "13:!"]
        );
    }
}
