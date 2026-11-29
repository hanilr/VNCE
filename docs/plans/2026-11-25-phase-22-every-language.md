# Plan: Phase 22 — Text in every language

**Date:** 2026-11-25
**Status:** Done on 2026-11-29 (the user asked on 2026-11-25 for support of the
characters of every language; the detailed plan below, step 1, was approved as a whole,
`ttf-parser` and the shaping option of step 6 were approved during the phase).

## Goal

A game made with vnce should show and take text in any language: Turkish, Greek,
Cyrillic, Arabic, Hebrew, Devanagari, Thai, Chinese, Japanese, Korean and emoji. The
terminal layer already measures text by grapheme clusters and display width
(`unicode-segmentation`, `unicode-width`), but the pixel font is ASCII only, the window
shows empty boxes for symbols missing from JetBrains Mono, there is no input method
(IME) for languages typed through one, and right-to-left text was never tried.

## What it adds

1. **A test set of scripts:** strings in each script above (with combining marks,
   wide CJK symbols, emoji with ZWJ sequences and skin tones, right-to-left text) run
   through `Buffer::set_string`, `Paragraph` wrapping and truncation, `List` and the
   terminal diff; snapshot tests show where cells go wrong.
2. **Font fallback in the window** (moved from Phase 20): symbols missing from the
   bundled font are taken from fonts installed on the system, so text in any language
   shows instead of empty boxes; wide symbols keep two cells; color emoji where the
   system font has them.
3. **More pixel fonts:** the built-in 5×7 font gains Latin Extended (Turkish and the
   other European languages), Greek and Cyrillic; `Font` loads bitmap fonts (BDF) and
   rasterizes TrueType / OpenType fonts at a pixel size, so games can bring a font for
   any script into a `Canvas`.
4. **Text input through an IME** (window): `winit`'s IME events become engine events
   (preedit text and the committed text), with the candidate window placed at the
   cursor; `TextInput` (Phase 19) uses them. In a terminal, the terminal's own IME
   already sends the finished text.
5. **Right-to-left text (research first):** what terminals do with Arabic and Hebrew
   (most show logical order, some reorder), whether vnce should reorder lines itself
   (the Unicode bidi algorithm) and shape Arabic letters in the window. Implemented
   only where the research shows it works the same everywhere; otherwise documented.

## Steps (one commit each)

1. Plan details: the libraries, the scripts in the test set, the RTL research.
2. The test set and fixes in `vnce_core`, `vnce_term` and `vnce_ui`.
3. Font fallback in the window.
4. Built-in font extended; BDF and TrueType loading for `Font`.
5. IME events and their use in `TextInput`.
6. Right-to-left research, and what it decides.
7. A tutorial note, an example screen with every script, changelog, closing.

## Dependencies (to be approved)

- `fontdb` to find fonts installed on the system (MIT), only in `vnce-window`.
- A font rasterizer for `Font` (`fontdue` or `ab_glyph`, both MIT / Apache-2.0); the one
  `vnce-window` already uses is preferred, behind a feature of `vnce-raster`.
- Possibly `unicode-bidi` (MIT / Apache-2.0) and a shaper (`rustybuzz`, MIT) after the
  research in step 6.

## Risks / open questions

- Terminals disagree on the width of some symbols (emoji with variation selectors,
  some CJK punctuation); vnce follows `unicode-width` and documents the exceptions.
- System fonts differ between machines; the bundled font stays the first choice so the
  look does not change where it has the symbol.
- Arabic shaping and right-to-left lines are large topics; this phase may end with a
  documented limit instead of full support.

## Plan details (step 1, 2026-11-29)

### What the code does today

- The terminal layer measures text by grapheme clusters and display width; this is
  sound and stays.
- The window (`vnce-window/src/glyphs.rs`) draws only the first `char` of a cell's
  symbol, so combining marks (the accent of a decomposed `é`, Devanagari vowel signs,
  Hebrew points) are lost; every character missing from JetBrains Mono becomes an empty
  box; `Key::Character` text keeps only its first character (dead keys and composed
  input can give more); the input method is never enabled.
- The pixel font of `vnce-raster` has ASCII and the Turkish letters only.
- `fontdue` (the window's rasterizer) draws outlines in one color and does no shaping:
  joined Arabic letters and Devanagari conjuncts need a shaper.

### Decisions (asked on 2026-11-29)

- **Emoji in the window are drawn in one color** (the text color), from system fonts that
  have outlines for them (for example Segoe UI Emoji / Symbol on Windows). Color emoji
  (COLR, sbix, CBDT) would need a second font library (`swash`); they are documented as a
  limit, to add later.
- **The built-in 5 × 7 font gains Latin-1, Latin Extended-A, Greek and Cyrillic** (about
  250 letters, drawn by hand). Other scripts come in through BDF or TrueType fonts.
- **`fontdb` 0.24 (MIT)** is added to `vnce-window` only, to find system fonts (it reads
  the fontconfig configuration on Linux itself, in pure Rust).
- `unicode-bidi` and `rustybuzz` are not added now; step 6 reports and the user decides.

### Steps in detail

2. **Test set** (`vnce-core/tests/scripts.rs` and tests in `vnce-ui`): one line in every
   script (Turkish, Greek, Cyrillic, Arabic, Hebrew, Devanagari, Thai, Chinese, Japanese,
   Korean) and emoji (ZWJ families, skin tones, flags, keycaps, variation selectors),
   through `Buffer::set_string`, the diff, `Paragraph` wrapping and truncation, `List`
   and `TextInput` editing; fixes where cells go wrong.
3. **Font fallback in the window:** the bundled font first; a missing character is
   looked up in a short list of fonts per platform, then in every installed font; the
   result (font or none) is cached per character, and fonts are loaded only when needed.
   The other characters of a grapheme (combining marks, variation selectors are skipped)
   are drawn over the first in the same cells. Key text with more than one character is
   sent as one key per character.
4. **Pixel fonts:** the new letters in `BUILTIN`; `Font::from_bdf` (a small parser of
   the Glyph Bitmap Distribution Format, no dependency); `Font::from_ttf(bytes, px)`
   behind a `ttf` feature of `vnce-raster` (and `vnce`) with `fontdue`, turning outlines
   into the font's on / off pixels at a pixel size.
5. **IME:** `Event::Ime(ImeEvent)` with `Preedit { text, cursor }` and `Commit(text)`
   (`Event` is `#[non_exhaustive]`); `Context::set_ime(Option<Position>)` enables the
   input method with its candidate window at a cell (or disables it) through a new
   `WindowRequest`; terminals ignore it (their own IME sends the finished text).
   `TextInputState` takes `Event::Ime` (committed text inserted, the preedit shown
   underlined at the cursor).
6. **Right-to-left and shaping research:** what terminals show for Arabic and Hebrew,
   whether the engine should reorder lines (bidi) and shape Arabic in the window; a report
   here, then the user decides.
7. **Closing:** an example screen with every script (`scripts` example, terminal and
   window), a tutorial note, ARCHITECTURE, CHANGELOG, full checks.

## Results

### 2. The test set

New tests: `vnce-core/tests/scripts.rs` (cells, truncation, writing over wide symbols,
the diff rebuilding the screen), `vnce-term/tests/robustness.rs`
(`every_script_reaches_the_screen_exactly`: 600 random frames of script pieces through
the terminal's output into the emulated screen) and `vnce-ui/tests/scripts.rs` (wrapped
and cut paragraphs, lists, text fields), over Turkish, Greek, Cyrillic, Arabic, Hebrew,
Devanagari, Thai, Chinese, Japanese, Korean (also conjoining jamo), emoji (skin tones,
a ZWJ family, a flag, a keycap, variation selectors) and stacked combining marks.

Findings:

- The buffer, the diff and the terminal output were right for every script.
- **Fixed:** `TextInputState::insert` could leave the cursor inside a grapheme when the
  typed character joined the grapheme after it (a letter typed in front of a lone
  combining mark); Backspace then deleted only the letter. The cursor now moves after
  the whole grapheme.
- Widths follow `unicode-width` per grapheme, as terminals give each grapheme its cells.
  `str::width` of a whole string can differ: it counts the Arabic lam-alef `لا` as one
  column, but the letters are two graphemes and get a cell each; vnce sums graphemes
  everywhere (`Span::width`, `Buffer::set_string`, the widgets), so it is consistent.
- Some Devanagari clusters are three columns wide (`त्रि`); an area narrower than a
  grapheme cannot show it, and it is left out (as a wide symbol is in a one-column area).

### 3. Font fallback in the window

`vnce-window/src/fallback.rs`: the first time a symbol is missing from JetBrains Mono,
the system's fonts are listed with `fontdb`; a short list of families per platform comes
first (Windows: Segoe UI, Segoe UI Symbol / Emoji, Nirmala UI, Leelawadee UI, Microsoft
YaHei, Yu Gothic, Malgun Gothic, ...; macOS and Linux have their own), then every other
font. Each font's character map is read with `ttf-parser` once (microseconds; added with
the user's approval on 2026-11-29 after measuring that loading a large CJK font with
`fontdue` takes 160–210 ms, too slow to check many fonts), kept as ranges, and only the
font that has a wanted character is loaded for drawing. Fonts without outlines (color
bitmap emoji fonts) are skipped. Answers are kept per character, also when the font size
changes.

A symbol's characters are now laid out one after the other (combining marks have no
advance, so they land on their letter), each from the bundled font or a system font, and
shrunk when they do not fit the cells; joiners, variation selectors and tags are skipped,
and emoji sequences (ZWJ, skin tones) are drawn by their first emoji.

Keys: a press sends the characters it typed (`KeyEvent::text`: `é` from a dead key and
`e`, several characters from a compose sequence) instead of the key's own character, and
its release releases exactly those keys. With Ctrl or Alt the key itself counts.

Checked on Windows with the new `scripts` example (`--features window`,
`VNCE_WINDOW_SCREENSHOT`): Greek, Cyrillic, Chinese, Japanese, Korean, Thai, symbols and
emoji show from system fonts instead of boxes. Limits that remain: no shaping, so Arabic
letters do not join and Devanagari clusters are not reordered (step 6); stacked combining
marks overlap; Hangul written as conjoining jamo shows the jamo side by side. The first
missing symbol lists the system's fonts (well under a second on the test machine in a
release build; about 10 s for a scan of every font in a debug build), and a new fallback
font takes up to a few hundred milliseconds to load.

### 4. Pixel fonts

- The built-in 5 × 7 font gained 375 glyphs (table `EXTENDED` in `vnce-raster/src/font.rs`):
  Latin-1 letters and symbols, all of Latin Extended-A, Greek (with tonos and dialytika)
  and Cyrillic (Russian, Ukrainian, Belarusian, Serbian, Macedonian; also `Ґ ґ`).
  Accented Latin letters were generated from five-row bases and marks (the mark in the
  top two rows, or one row and a gap for dots and bars as the Turkish letters have it;
  letters with a cedilla or ogonek are raised one row), the rest drawn by hand, then all
  checked by eye in a 5 × enlarged picture. The existing ASCII and Turkish glyphs did not
  change.
- `Font::from_bdf(text)`: a BDF parser without dependencies. The cell is the most common
  advance; glyphs advancing about twice as far are wide; glyphs keep the file's baseline;
  encodings are taken as Unicode code points; broken files give a `FontError`.
- `Font::from_ttf(bytes, px)` (feature `ttf` of `vnce-raster` and of `vnce`, with
  `fontdue`): every character of the font, lit where it covers half a pixel or more; the
  cell is as wide as `M` (else the most common advance) and as tall as the font's line.
- Fonts now have wide glyphs (`Font::is_wide`): they take two cells in `measure` and
  `Canvas::text`, as in a terminal. Fonts from text art have none.

### 5. Input methods (IME)

- `Event::Ime(ImeEvent)` in `vnce-term`: `ImeEvent::Preedit { text, cursor }` (text being
  composed; empty ends the composition) and `ImeEvent::Commit(text)`. Both enums are
  `#[non_exhaustive]`, so this adds to the API without breaking it.
- `WindowRequest::Ime(Option<Position>)` and `Context::set_ime(Option<Position>)`: the
  window turns the input method on with its candidate window at that cell, or off.
  It switches only when on / off changes (switching it on again can drop a composition)
  and moves the candidate window only when the cell changes, so a game can call it
  every frame. Terminals ignore it; their own input method sends the finished text.
- `TextInputState` takes `Event::Ime`: composed text is drawn at the cursor, underlined,
  without being part of the text (`preedit()`); committed text is inserted.
  `cursor_cell()` gives the cell of the cursor from the last focused draw, for
  `Context::set_ime`. The `scripts` example does this.

Checked by unit tests (composition, commit, cursor cell, the window's request handling
compiles against `winit`'s IME API). Typing through a real input method (for example
the Microsoft Japanese IME) could not be done from this session; the user is asked to
try it with `cargo run --example scripts --features window`.

### 6. Right-to-left text and shaping: research (2026-11-29)

What vnce does today: text is stored and sent in logical order (the order it is typed),
one grapheme per cell or two. Arabic and Hebrew therefore come out left to right in
terminals that do not reorder, Arabic letters unjoined; in the window the same, and
Devanagari / Thai clusters are drawn without shaping (vowel signs in logical order).

What terminals do (from project pages and issue trackers; Windows Terminal and current
kitty / iTerm2 versions could not be confirmed and are marked "likely"):

| Terminal | Reorders right-to-left text | Joins Arabic letters |
| --- | --- | --- |
| GNOME Terminal and other VTE terminals (since GNOME 3.34) | yes, implicitly | yes |
| Konsole / QTermWidget | yes | yes |
| mlterm | yes | yes |
| WezTerm | preliminary, off by default | partly |
| kitty, Alacritty, PuTTY | no | no |
| Windows Terminal, iTerm2 | likely no | — |

Consequences:

- If vnce reordered lines itself (writing cells in visual order), terminals that reorder
  implicitly (VTE, Konsole, mlterm) would reverse them again and show them wrong. There
  is a proposed escape sequence to turn implicit reordering off (the 2019 "BiDi in
  terminal emulators" proposal, implemented by VTE), but not by the others. So in
  terminals vnce should keep logical order; text shows right where the terminal does
  bidi and left-to-right elsewhere. A game that targets terminals without bidi could
  reorder its own strings.
- In the native window vnce draws everything itself, so it can show right-to-left text
  correctly everywhere: reorder each row's right-to-left runs for display (the Unicode
  Bidirectional Algorithm, `unicode-bidi`, MIT / Apache-2.0, small, no dependencies of
  its own) and join Arabic letters (either a built-in table of the Arabic joining types
  and presentation forms, no dependency, which the Windows / macOS / Noto fonts draw;
  or a full shaper).
- Full shaping (Devanagari, Thai, Khmer, Myanmar clusters, Arabic ligatures, mark
  positioning) needs a shaper: `rustybuzz` (MIT, a port of HarfBuzz) is the choice in
  Rust; it is a much larger piece of work in the window's glyph cache (shaping runs of
  cells instead of single symbols) and a larger dependency.

Options for the user (asked on 2026-11-29):

1. Window: bidi reordering per row with `unicode-bidi` and Arabic joining with a
   built-in table; terminals keep logical order (documented). Devanagari / Thai stay
   unshaped (documented). (Recommended: right-to-left languages become readable in the
   window, one small dependency.)
2. As 1, and full shaping with `rustybuzz` in the window.
3. Nothing now: document the limits.

Sources: [LWN on terminals and bidi](https://lwn.net/Articles/750702/),
[GNOME Terminal 3.33.3 brings RTL/BiDi support](https://lists.gnome.org/archives/gnome-i18n/2019-July/msg00001.html),
[kitty issue 2109](https://www.Github.com/kovidgoyal/kitty/issues/2109),
[terminal feature notes (gist)](https://gist.github.com/XVilka/a0e49e1c65370ba11c17),
[Arch forum on RTL terminals](https://bbs.archlinux.org/viewtopic.php?id=284849),
[PuTTY wishlist: bidi](https://putty.cs.utah.edu/wishlist/bidi.html),
[mlterm](https://wiki.ubuntu.com/Mlterm),
[Unicode list: BiDi in terminal emulators](https://www.unicode.org/mail-arch/unicode-ml/y2019-m01/0386.html),
[iTerm2 right-to-left discussion](https://groups.google.com/g/iterm2-discuss/c/wJmpyTnA8S8).

**Decision (2026-11-29):** option 2: right-to-left reordering and full shaping in the
window, with `unicode-bidi` and `rustybuzz`; terminals keep logical order.

### 6. Right-to-left text and shaping in the window

- `vnce-window/src/layout.rs`: a row with right-to-left or complex text (Hebrew, Arabic
  and the other scripts from U+0590 to U+08FF, the Indic scripts, Thai, Lao, Tibetan,
  Myanmar, Khmer, Mongolian, presentation forms) is cut into segments at box drawing,
  blocks, braille and pixel-mode symbols, at gaps of two or more blank cells and where
  the style changes. Each segment runs through the Unicode Bidirectional Algorithm
  (`unicode-bidi`, paragraph direction from its first strong character) and its visual
  runs are placed left to right over the segment's cells: right-to-left runs, and
  left-to-right runs of complex script (with single spaces between their words), become
  shaped runs; everything else stays one cell at a time. Borders, padding and the rest
  of the row never move.
- `Font::run` shapes a run with `rustybuzz` (Arabic joining, mark placement, Indic
  reordering and conjuncts, mirrored brackets) using the bundled font if it has every
  character, else the system font that has the first one it lacks (its bytes are copied
  once, only for fonts that shape something), rasterizes the glyphs with `fontdue`
  (`rasterize_indexed`), aligns right-to-left runs to the right edge and left-to-right
  runs to the left, and shrinks the run to fit its cells. The renderer cuts the picture
  into one atlas tile per column and keeps the tiles by text, direction, width and
  style, so a shaped run costs a hash lookup on later frames.
- Cost for rows without such text: one byte check per cell (characters from U+0590 on
  start with a byte of 0xD6 or more). A full screen of plain text in the window
  renderer: 0.42 → 0.45 ms per frame (interleaved, six runs each).
- Limits: a style change inside right-to-left text (the text field's cursor in an Arabic
  word) splits it into two segments that are reordered separately; vertical text and
  Mongolian's vertical form are not supported; terminals show logical order (correct in
  the terminals that do bidi themselves).

Checked with the `scripts` example in a window on Windows: Arabic joined and right to
left, Hebrew with points, Devanagari conjuncts and vowel signs in place, Thai with its
marks. New tests: `layout` (visual order, borders and blank gaps stay, Latin stays out
of complex runs) and `runs_are_shaped_and_aligned` (skipped without an Arabic font).

### 7. Closing

- Example `scripts` (a line in Turkish, German, Polish, Greek, Cyrillic, Arabic, Hebrew,
  Devanagari, Thai, Chinese, Japanese, Korean, emoji, combining marks, symbols and box
  drawing, and a text field with the input method), with a smoke test.
- Tutorial chapter 6 gained "Text in every language" (compiled with the tutorial's
  doctests); ARCHITECTURE describes the window's fonts, shaping and input method;
  CHANGELOG lists the additions; the README lists the example.
- Checks: `cargo fmt --check`, `cargo clippy` (default, `--no-default-features`,
  `--all-features`, `vnce-window` without `gamepad`), `cargo doc` with warnings as
  errors, `cargo test` in the three feature sets.

New dependencies, all approved: `fontdb` 0.24 (MIT), `ttf-parser` 0.25 (MIT / Apache-2.0,
already in the build through `fontdue`), `unicode-bidi` 0.3 (MIT / Apache-2.0) and
`rustybuzz` 0.20 (MIT), all in `vnce-window` only; `fontdue` became an optional
dependency of `vnce-raster` (feature `ttf`).

Open for the user: typing through a real input method (Microsoft Japanese / Chinese /
Korean IME) in `cargo run --example scripts --features window`.
