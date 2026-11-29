//! Widgets with text in every script (Phase 22): wrapping, truncation, lists and text
//! fields keep graphemes whole and never leave half of a wide symbol.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;
use vnce_core::{Buffer, Rect, Size};
use vnce_term::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use vnce_ui::{List, ListState, Paragraph, StatefulWidget, TextInput, TextInputState, Widget};

/// One line in each script, and emoji of every kind.
const LINES: [&str; 13] = [
    "Çalışkan öğrenci şu ağacı İzmir'de gördü.",
    "Καλημέρα κόσμε, ὦ φίλε!",
    "Съешь же ещё этих мягких французских булок.",
    "مرحبا بالعالم، لا إله",
    "שָׁלוֹם עוֹלָם",
    "नमस्ते दुनिया, क्षत्रिय",
    "สวัสดีชาวโลก น้ำ",
    "你好，世界。漢字",
    "こんにちは、世界！カタカナ",
    "안녕하세요 세계 한글",
    "😀 👍🏽 👨\u{200d}👩\u{200d}👧\u{200d}👦 🇹🇷 1\u{fe0f}\u{20e3} ❤\u{fe0f} ✈",
    "e\u{301} a\u{308}\u{304} Z\u{335}\u{30d}",
    "Score: 42 点 ★ — ok",
];

/// The symbols of every row (continuation cells skipped).
fn rows(buffer: &Buffer) -> Vec<String> {
    let size = buffer.size();
    (0..size.height)
        .map(|y| {
            (0..size.width)
                .filter_map(|x| buffer.cell(x, y))
                .filter(|cell| !cell.is_continuation())
                .map(|cell| cell.symbol().to_owned())
                .collect()
        })
        .collect()
}

/// Every wide cell is followed by its continuation cells, and only there.
fn assert_consistent(buffer: &Buffer, context: &str) {
    let size = buffer.size();
    for y in 0..size.height {
        let mut owed = 0;
        for x in 0..size.width {
            let cell = buffer.cell(x, y).unwrap();
            assert_eq!(cell.is_continuation(), owed > 0, "{context}: ({x}, {y})");
            owed = if owed > 0 {
                owed - 1
            } else {
                cell.width().saturating_sub(1)
            };
        }
        assert_eq!(owed, 0, "{context}: row {y} cuts a wide symbol");
    }
}

/// The visible graphemes of `text`, without whitespace.
fn letters(text: &str) -> Vec<&str> {
    text.graphemes(true)
        .filter(|g| g.width() > 0 && !g.chars().all(char::is_whitespace))
        .collect()
}

#[test]
fn wrapped_paragraphs_keep_every_grapheme() {
    for line in LINES {
        // Every width that fits the widest grapheme (some Devanagari clusters take three
        // columns; a narrower area cannot show them at all).
        let widest = line
            .graphemes(true)
            .map(UnicodeWidthStr::width)
            .max()
            .unwrap();
        for width in u16::try_from(widest).unwrap()..24 {
            let paragraph = Paragraph::new(line).wrap(true);
            let height = u16::try_from(paragraph.line_count(width)).unwrap();
            let mut buffer = Buffer::empty(Size::new(width, height));
            paragraph.render(Rect::new(0, 0, width, height), &mut buffer);
            let context = format!("{line:?} in {width}");
            assert_consistent(&buffer, &context);
            let shown = rows(&buffer).concat();
            assert_eq!(letters(&shown), letters(line), "{context}");
        }
    }
}

#[test]
fn cut_paragraphs_show_a_prefix_and_an_ellipsis() {
    for line in LINES {
        for width in 1..30 {
            let mut buffer = Buffer::empty(Size::new(width, 1));
            Paragraph::new(line)
                .ellipsis(true)
                .render(Rect::new(0, 0, width, 1), &mut buffer);
            let context = format!("{line:?} in {width}");
            assert_consistent(&buffer, &context);
            let shown = rows(&buffer).concat();
            let shown = shown.trim_end().trim_end_matches('…');
            let full: String = letters(line).concat();
            assert!(
                full.starts_with(&letters(shown).concat()),
                "{context}: {shown:?}"
            );
        }
    }
}

#[test]
fn lists_keep_wide_symbols_whole() {
    let list = List::new(LINES).highlight_symbol("▶ ");
    for width in 1..20 {
        for selected in [0, 7, 10] {
            let mut buffer = Buffer::empty(Size::new(width, 5));
            let mut state = ListState::with_selected(Some(selected));
            list.render(Rect::new(0, 0, width, 5), &mut buffer, &mut state);
            assert_consistent(&buffer, &format!("list in {width}, {selected}"));
        }
    }
}

fn press(code: KeyCode) -> Event {
    Event::Key(KeyEvent {
        code,
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
    })
}

#[test]
fn text_fields_edit_whole_graphemes() {
    for line in LINES {
        // Typed one character at a time (as keys arrive), sequences join into graphemes.
        let mut state = TextInputState::new();
        for c in line.chars() {
            state.handle_event(&press(KeyCode::Char(c)));
        }
        assert_eq!(state.text(), line);
        let graphemes: Vec<&str> = line.graphemes(true).collect();
        assert_eq!(state.len(), graphemes.len(), "{line:?}");
        assert_eq!(state.cursor(), graphemes.len());
        // Left and right move by graphemes; backspace removes one whole grapheme.
        state.handle_event(&press(KeyCode::Left));
        state.handle_event(&press(KeyCode::Left));
        assert_eq!(state.cursor(), graphemes.len() - 2);
        state.handle_event(&press(KeyCode::Backspace));
        let mut expected = graphemes.clone();
        expected.remove(graphemes.len() - 3);
        assert_eq!(state.text(), expected.concat(), "{line:?}");
        // Drawn in a narrow field at every cursor position, the field stays whole.
        for width in 1..12 {
            for cursor in 0..=state.len() {
                state.set_cursor(cursor);
                let mut buffer = Buffer::empty(Size::new(width, 1));
                TextInput::new().focused(true).render(
                    Rect::new(0, 0, width, 1),
                    &mut buffer,
                    &mut state,
                );
                assert_consistent(&buffer, &format!("{line:?} in {width} at {cursor}"));
            }
        }
    }
}

#[test]
fn inserting_before_a_combining_mark_keeps_the_cursor_on_a_boundary() {
    // A letter typed in front of "é" (written as e + U+0301) joins nothing; a letter typed
    // in front of a lone accent joins it: the cursor must end after that whole grapheme.
    let mut state = TextInputState::with_text("e\u{301}x");
    state.set_cursor(0);
    assert!(state.insert('a'));
    assert_eq!(state.text(), "ae\u{301}x");
    assert_eq!(state.cursor(), 1);
    // Typing a base letter in front of a lone accent at the start makes one grapheme.
    let mut state = TextInputState::with_text("\u{301}x");
    state.set_cursor(0);
    assert!(state.insert('e'));
    assert_eq!(state.text(), "e\u{301}x");
    assert_eq!(state.cursor(), 1, "after the whole e + accent");
    assert!(state.backspace());
    assert_eq!(state.text(), "x", "the whole grapheme is deleted");
}
