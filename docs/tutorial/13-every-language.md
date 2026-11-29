# 13. Text in every language

Players type their names in Turkish, read menus in Greek and chat in Japanese. vnce
keeps text as Unicode everywhere and measures it the way terminals draw it, so the same
code works for every script.

## Cells

A cell holds one *grapheme*: what a reader sees as one character, even when it is made of
several code points (a letter with combining accents, a flag, an emoji with a skin tone).
Wide characters (Chinese, Japanese, Korean, most emoji) take two cells. `set_string`
handles all of this and returns where the text ended:

```rust
use vnce::vnce_core::{Buffer, Size, Style};

let mut buffer = Buffer::empty(Size::new(20, 1));
let end = buffer.set_string(0, 0, "Çay 日本 e\u{301}", Style::new());
// Ç a y space (4) + 日 本 (2 × 2) + space (1) + é made of e and a combining accent (1).
assert_eq!(end, 10);
assert_eq!(buffer.cell(4, 0).unwrap().symbol(), "日");
assert_eq!(buffer.cell(9, 0).unwrap().symbol(), "e\u{301}");
```

`Paragraph` wraps at word boundaries and never splits a wide character or a grapheme;
lines that do not fit end with `…`. Lay out by display width, never by `str::len` (bytes)
or `chars().count()`.

In a terminal, what shows is up to the terminal's font: most show every script, some
draw emoji or right-to-left text oddly. The native window (chapter 11) draws everything
itself: symbols its bundled font lacks come from the fonts installed on the system,
combining marks sit on their letter, Arabic and Hebrew run right to left and scripts
that join their letters (Arabic, Indic, Thai) are shaped. The `scripts` example shows a
line in sixteen scripts: `cargo run --example scripts --features vnce/window`.

## Pixel fonts

Text drawn into a canvas (`canvas.text`, chapter 3) uses a bitmap font. The built-in 5 × 7
font has ASCII, Latin-1 and Latin Extended-A (Turkish, Polish, Czech, …), Greek and
Cyrillic:

```rust
use vnce::vnce_raster::{Canvas, Font, Rgba};

let font = Font::builtin();
assert!("Şimdi Καλημέρα Привет".chars().all(|c| c == ' ' || font.has_glyph(c)));
let mut canvas = Canvas::new(160, 9);
canvas.text(font, 1, 1, "Şimdi Καλημέρα", Rgba::WHITE);
```

For other scripts bring a font. `Font::from_bdf` reads BDF bitmap fonts (many pixel fonts
for CJK come in this format); with the `ttf` feature, `Font::from_ttf` rasterizes a
TrueType or OpenType font at a pixel size. Characters that advance twice as far are
wide, as in a terminal (`font.is_wide(c)`):

```rust,no_run
use vnce::vnce_raster::{Canvas, Font, Rgba};

let font = Font::from_ttf(&std::fs::read("NotoSansJP-Regular.ttf")?, 16.0)?;
let mut canvas = Canvas::new(320, 24);
canvas.text(&font, 2, 2, "こんにちは、世界", Rgba::WHITE);
# Ok::<(), Box<dyn std::error::Error>>(())
```

Ship the font with the game's assets (chapter 4's `Assets::bytes`) and check its license.

## Typing

`TextInputState` (chapter 6) edits graphemes: Backspace removes a whole `é` or emoji,
and the cursor never stops inside one. Keys arrive as the keyboard's layout typed them,
including dead keys (`^` then `e` gives `ê`).

Chinese, Japanese and Korean are typed through an *input method* (IME), which composes
text before it is committed. In a terminal the terminal's own input method sends the
finished text. In a window, turn the input method on while a text field has the focus,
at the field's cursor, and give its events to the field:

```rust,no_run
use vnce::vnce_core::Rect;
use vnce::vnce_runtime::{Context, Game};
use vnce::vnce_term::{Event, Frame};
use vnce::vnce_ui::{StatefulWidget, TextInput, TextInputState};

struct NameScreen {
    name: TextInputState,
}

impl Game for NameScreen {
    fn event(&mut self, _ctx: &mut Context, event: &Event) {
        // Keys, pastes and the input method's text (`Event::Ime`).
        self.name.handle_event(event);
    }

    fn update(&mut self, _ctx: &mut Context) {}

    fn render(&mut self, ctx: &Context, frame: &mut Frame<'_>) {
        TextInput::new()
            .focused(true)
            .render(Rect::new(2, 2, 30, 1), frame.buffer_mut(), &mut self.name);
        // The candidate window opens at the cursor; `None` turns the input method off.
        ctx.set_ime(self.name.cursor_cell());
    }
}
```

While the input method composes, `name.preedit()` holds the composed text; the field
shows it underlined at the cursor until it is committed.

That's the end of the tutorial. The examples in the repository put it all together; the
[front page](../index.md) lists them.
