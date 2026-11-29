//! Text in every script through the buffer (Phase 22): every grapheme lands in the cells
//! its display width says, wide symbols keep their continuation cells whatever is written
//! over them, text is cut only between graphemes, and the diff sends each grapheme once.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;
use vnce_core::{Buffer, Size, Style};

/// One line in each script, and emoji of every kind.
const LINES: [(&str, &str); 14] = [
    ("Turkish", "Çalışkan öğrenci şu ağacı İzmir'de gördü."),
    ("Greek", "Καλημέρα κόσμε, ὦ φίλε!"),
    ("Cyrillic", "Съешь же ещё этих мягких французских булок."),
    ("Arabic", "مرحبا بالعالم، لا إله"),
    ("Hebrew", "שָׁלוֹם עוֹלָם"),
    ("Devanagari", "नमस्ते दुनिया, क्षत्रिय"),
    ("Thai", "สวัสดีชาวโลก น้ำ"),
    ("Chinese", "你好，世界。漢字"),
    ("Japanese", "こんにちは、世界！カタカナ"),
    ("Korean", "안녕하세요 세계 한글"),
    (
        "Emoji",
        "😀 👍🏽 👨\u{200d}👩\u{200d}👧\u{200d}👦 🇹🇷 1\u{fe0f}\u{20e3} ❤\u{fe0f} ✈",
    ),
    ("Combining", "e\u{301} a\u{308}\u{304} Z\u{335}\u{30d}"),
    ("Mixed", "Score: 42 点 ★ — ok"),
    ("Hangul jamo", "\u{1100}\u{1161}\u{11A8} 각"),
];

const WIDTH: u16 = 80;

/// The columns a line takes: the sum of its graphemes' widths. (`str::width` of the whole
/// line can be less: it counts the Arabic lam-alef `لا` as one column, but the two letters
/// are two graphemes and terminals give each its own cell.)
fn columns(line: &str) -> usize {
    line.graphemes(true).map(UnicodeWidthStr::width).sum()
}

/// The symbols of a row, without continuation cells.
fn row_text(buffer: &Buffer, y: u16) -> String {
    (0..buffer.area().width)
        .filter_map(|x| buffer.cell(x, y))
        .filter(|cell| !cell.is_continuation())
        .map(vnce_core::Cell::symbol)
        .collect()
}

/// Every wide cell is followed by its continuation cells, and continuation cells appear
/// only there.
fn assert_consistent(buffer: &Buffer, context: &str) {
    for y in 0..buffer.area().height {
        let mut owed = 0;
        for x in 0..buffer.area().width {
            let cell = buffer.cell(x, y).unwrap();
            if owed > 0 {
                assert!(
                    cell.is_continuation(),
                    "{context}: ({x}, {y}) should continue"
                );
                owed -= 1;
            } else {
                assert!(
                    !cell.is_continuation(),
                    "{context}: ({x}, {y}) continues nothing"
                );
                owed = cell.width().saturating_sub(1);
            }
        }
        assert_eq!(owed, 0, "{context}: a wide symbol is cut at row {y}");
    }
}

#[test]
fn every_script_fills_the_cells_its_width_says() {
    for (name, line) in LINES {
        let mut buffer = Buffer::empty(Size::new(WIDTH, 1));
        let end = buffer.set_string(0, 0, line, Style::new());
        assert_eq!(usize::from(end), columns(line), "{name}");
        assert_consistent(&buffer, name);
        let visible: String = line.graphemes(true).filter(|g| g.width() > 0).collect();
        let shown = row_text(&buffer, 0);
        assert_eq!(shown.trim_end(), visible.trim_end(), "{name}");
        // Every grapheme is one cell's symbol, never split over cells.
        for grapheme in line.graphemes(true).filter(|g| g.width() > 0) {
            assert!(
                buffer.cells().iter().any(|c| c.symbol() == grapheme),
                "{name}: {grapheme:?} was split"
            );
        }
    }
}

#[test]
fn text_is_cut_between_graphemes() {
    for (name, line) in LINES {
        for max in 0..=u16::try_from(columns(line)).unwrap() + 1 {
            let mut buffer = Buffer::empty(Size::new(WIDTH, 1));
            let end = buffer.set_stringn(0, 0, line, max, Style::new());
            assert!(end <= max, "{name} {max}");
            assert_consistent(&buffer, name);
            // What was written is a prefix of the line's graphemes.
            let shown = row_text(&buffer, 0);
            let visible: String = line.graphemes(true).filter(|g| g.width() > 0).collect();
            assert!(
                visible.starts_with(shown.trim_end()),
                "{name} {max}: {shown:?}"
            );
        }
        // At the right edge of the buffer, too.
        let mut buffer = Buffer::empty(Size::new(WIDTH, 1));
        for x in WIDTH - 6..WIDTH {
            buffer.set_string(x, 0, line, Style::new());
            assert_consistent(&buffer, name);
        }
    }
}

#[test]
fn writing_over_wide_symbols_keeps_the_row_whole() {
    for (name, line) in LINES {
        for x in 0..12 {
            for over in ["x", "字", "👍🏽", "e\u{301}", "ab"] {
                let mut buffer = Buffer::empty(Size::new(WIDTH, 1));
                buffer.set_string(0, 0, line, Style::new());
                buffer.set_string(x, 0, over, Style::new());
                assert_consistent(&buffer, &format!("{name}, {over:?} at {x}"));
                assert!(row_text(&buffer, 0).contains(over), "{name} {over:?} {x}");
            }
        }
    }
}

#[test]
fn the_diff_rebuilds_the_screen() {
    let size = Size::new(WIDTH, 3);
    let mut screen = Buffer::empty(size);
    let mut previous = Buffer::empty(size);
    for (frame, (name, line)) in LINES.iter().enumerate() {
        let mut next = Buffer::empty(size);
        let (_, other) = LINES[(frame + 5) % LINES.len()];
        next.set_string(0, 0, line, Style::new());
        next.set_string(u16::try_from(frame % 3).unwrap(), 1, other, Style::new());
        next.set_string(1, 2, line, Style::new());
        // A terminal writes every update where it says; continuation cells are never sent.
        for update in next.diff_iter(&previous) {
            assert!(!update.cell.is_continuation(), "{name}");
            screen.set_symbol(update.x, update.y, update.cell.symbol(), Style::new());
        }
        for y in 0..size.height {
            assert_eq!(row_text(&screen, y), row_text(&next, y), "{name}, row {y}");
        }
        previous = next;
    }
}
