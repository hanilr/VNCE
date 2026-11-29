//! Text in every language: a line in each script, emoji, combining marks, and a text
//! field to type into (with the keyboard's layout, dead keys and, in a window, the input
//! method).
//!
//! Run with:
//!
//! ```sh
//! cargo run --example scripts                     # in the terminal
//! cargo run --example scripts --features window   # in a native window
//! ```
//!
//! In a window, symbols the bundled font lacks come from the fonts installed on the
//! system, and the input method (for Chinese, Japanese, Korean, ...) opens at the field's
//! cursor. Type into the field · `Esc`: quit.

use vnce::vnce_core::{Color, Rect, Style};
use vnce::vnce_runtime::{Context, Game, RunConfig, RunError};
use vnce::vnce_term::{Event, Frame, KeyCode};
use vnce::vnce_ui::{
    Block, BorderType, Paragraph, StatefulWidget, TextInput, TextInputState, Widget,
};

/// One line in each script, and emoji of every kind.
const LINES: [(&str, &str); 16] = [
    ("Turkish", "Çalışkan öğrenci şu ağacı İzmir'de gördü."),
    ("German", "Größe, Übermut, Straße — Fußgänger"),
    ("Polish", "Zażółć gęślą jaźń"),
    ("Greek", "Καλημέρα κόσμε, ὦ φίλε!"),
    ("Cyrillic", "Съешь же ещё этих мягких французских булок."),
    ("Arabic", "مرحبا بالعالم"),
    ("Hebrew", "שָׁלוֹם עוֹלָם"),
    ("Devanagari", "नमस्ते दुनिया"),
    ("Thai", "สวัสดีชาวโลก"),
    ("Chinese", "你好，世界。漢字"),
    ("Japanese", "こんにちは、世界！カタカナ"),
    ("Korean", "안녕하세요 세계"),
    ("Emoji", "😀 👍🏽 👨\u{200d}👩\u{200d}👧 🇹🇷 ❤\u{fe0f} ✈ ★ ♫"),
    (
        "Combining",
        "e\u{301} a\u{308}\u{304} n\u{303} Z\u{335}\u{30d}",
    ),
    ("Symbols", "→ ⇒ ∀x ∈ ℝ: x² ≥ 0 · € £ ¥ ₺ · ½ ¾"),
    ("Box", "┌─┬─┐ ╔═╗ ▁▂▃▄▅▆▇█ ⣿⡇"),
];

struct Scripts {
    input: TextInputState,
}

impl Game for Scripts {
    fn event(&mut self, ctx: &mut Context, event: &Event) {
        if let Event::Key(key) = event {
            if key.is_press() && key.code == KeyCode::Esc {
                ctx.quit();
                return;
            }
        }
        self.input.handle_event(event);
    }

    fn update(&mut self, _ctx: &mut Context) {}

    fn render(&mut self, ctx: &Context, frame: &mut Frame<'_>) {
        let area = frame.area();
        let buffer = frame.buffer_mut();
        let label = Style::new().fg(Color::Rgb(120, 200, 255));
        for (row, (name, line)) in (1..).zip(LINES) {
            if row + 4 >= area.height {
                break;
            }
            buffer.set_string(2, row, name, label);
            buffer.set_string(15, row, line, Style::new());
        }
        let y = (u16::try_from(LINES.len()).unwrap_or(0) + 2).min(area.height.saturating_sub(4));
        let field = Rect::new(2, y, area.width.saturating_sub(4).min(60), 3);
        TextInput::new()
            .focused(true)
            .placeholder("type here…")
            .block(
                Block::bordered()
                    .border_type(BorderType::Rounded)
                    .title(" text "),
            )
            .render(field, buffer, &mut self.input);
        // The field has the focus: the input method (in a window) opens at its cursor.
        ctx.set_ime(self.input.cursor_cell());
        let help = Rect::new(2, field.bottom(), area.width.saturating_sub(4), 1);
        Paragraph::new("Esc: quit")
            .style(Style::new().fg(Color::Rgb(140, 140, 160)))
            .render(help, buffer);
    }
}

fn main() -> Result<(), RunError> {
    let mut game = Scripts {
        input: TextInputState::new(),
    };
    vnce::run(&mut game, RunConfig::default())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use vnce::vnce_runtime::{RunConfig, ScriptedDriver, run_with};
    use vnce::vnce_term::{
        Capabilities, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, Terminal, TestBackend,
    };
    use vnce::vnce_ui::TextInputState;

    use super::Scripts;

    /// Types text in several scripts (with a combining accent), then quits with Esc.
    #[test]
    fn text_in_several_scripts_is_typed() {
        let mut driver = ScriptedDriver::new();
        let mut at = 100;
        for c in "ağaç 日本 ё".chars().chain(['\u{301}']) {
            driver.push_event(
                Duration::from_millis(at),
                Event::Key(KeyEvent {
                    code: KeyCode::Char(c),
                    modifiers: KeyModifiers::NONE,
                    kind: KeyEventKind::Press,
                }),
            );
            at += 20;
        }
        driver.push_event(
            Duration::from_millis(at + 100),
            Event::Key(KeyEvent {
                code: KeyCode::Esc,
                modifiers: KeyModifiers::NONE,
                kind: KeyEventKind::Press,
            }),
        );
        let terminal =
            Terminal::new(TestBackend::new(80, 24), Capabilities::default()).expect("terminal");
        let mut game = Scripts {
            input: TextInputState::new(),
        };
        run_with(&mut game, RunConfig::default(), terminal, driver).expect("the example runs");
        assert_eq!(game.input.text(), "ağaç 日本 ё\u{301}");
    }
}
