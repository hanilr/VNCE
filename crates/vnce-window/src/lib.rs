//! # `vnce_window`
//!
//! A native window for the Variation CLI Engine: the same games that run in a terminal
//! run in their own window, ready to be shipped like any other game.
//!
//! - Cells are drawn on the GPU from a glyph atlas of the bundled `JetBrains Mono` font;
//!   block elements, sextants, octants, braille and box drawing are drawn by code, so
//!   the engine's pixel modes line up exactly with the cell grid.
//! - Symbols the bundled font lacks (other scripts, emoji, symbols) come from the fonts
//!   installed on the system, found the first time one is missing; emoji are drawn in
//!   one color. A symbol in no installed font is an empty box.
//! - Right-to-left text (Arabic, Hebrew) is shown right to left and complex scripts
//!   (Arabic, Indic, Thai, ...) are shaped, while the buffer keeps logical order as in a
//!   terminal. The input method (IME) is turned on with `Context::set_ime` and its text
//!   arrives as [`Event::Ime`](vnce_term::Event::Ime).
//! - Images (`Frame::draw_image`) are textures in the window's real pixels
//!   ([`GraphicsMode::Native`](vnce_term::GraphicsMode::Native)), uploaded only when
//!   they change.
//! - Keys are reported with presses and releases (with the characters the keyboard
//!   layout typed, also through dead keys), the mouse in cells and pixels (five buttons,
//!   smooth and horizontal scrolling, cursor shapes, and a grabbed pointer with raw motion
//!   for mouse look), gamepads, and the close button as
//!   [`Event::Closed`](vnce_term::Event::Closed). F11 and Alt+Enter switch fullscreen.
//! - Windows that set no icon of their own show the VNCE icon ([`vnce_icon`]).
//!
//! ```no_run
//! use vnce_runtime::{Context, Game, RunConfig};
//! use vnce_term::Frame;
//! use vnce_window::WindowOptions;
//!
//! struct Hello;
//!
//! impl Game for Hello {
//!     fn update(&mut self, _ctx: &mut Context) {}
//!
//!     fn render(&mut self, _ctx: &Context, frame: &mut Frame<'_>) {
//!         frame
//!             .buffer_mut()
//!             .set_string(1, 1, "Hello from a window!", vnce_core::Style::new());
//!     }
//! }
//!
//! vnce_window::run(&mut Hello, RunConfig::default(), &WindowOptions::titled("Hello"))?;
//! # Ok::<(), vnce_runtime::RunError>(())
//! ```
//!
//! The bundled font is `JetBrains Mono` (SIL Open Font License 1.1, see `fonts/OFL.txt`).
//!
//! This crate is part of the **Variation** ecosystem.

// Pixel sizes, cell coordinates and colors are converted freely; every value stays far
// inside the target ranges (cells are at most 65 535, pictures at most a few thousand
// pixels).
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "pixel sizes and cell coordinates are small"
)]

mod atlas;
mod fallback;
mod gamepad;
mod glyphs;
mod keys;
mod layout;
mod renderer;
mod window;

use vnce_core::ColorDepth;
use vnce_runtime::{Game, RunConfig, RunError};
use vnce_term::{Capabilities, Terminal};

pub use window::{
    WindowBackend, WindowDriver, WindowError, WindowOptions, WindowSize, open, vnce_icon,
};

/// Runs `game` in a new window until it quits or the window is closed.
///
/// Must be called on the main thread (required by some platforms).
///
/// # Errors
///
/// Returns an error if the configuration is invalid or the window cannot be opened.
pub fn run<G: Game>(
    game: &mut G,
    config: RunConfig,
    options: &WindowOptions,
) -> Result<(), RunError> {
    let (backend, driver) = open(options).map_err(std::io::Error::from)?;
    let capabilities = Capabilities {
        color_depth: ColorDepth::TrueColor,
        key_release_events: true,
        ..Capabilities::default()
    };
    let mut terminal = Terminal::new(backend, capabilities)?;
    terminal.enter_mode(config.terminal)?;
    vnce_runtime::run_with(game, config, terminal, driver)
}
