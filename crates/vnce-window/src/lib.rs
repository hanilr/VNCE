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
//! Games usually use it through the [`vnce`](https://docs.rs/vnce) crate, as `vnce::window`.
//!
//! This crate is part of the **Variation** ecosystem.

// docs.rs shows which feature each item needs.
#![cfg_attr(docsrs, feature(doc_cfg))]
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
    run_in(backend, driver, game, config)
}

/// Runs `game` on an opened window.
fn run_in<G: Game>(
    backend: WindowBackend,
    driver: WindowDriver,
    game: &mut G,
    config: RunConfig,
) -> Result<(), RunError> {
    let capabilities = Capabilities::default()
        .with_color_depth(ColorDepth::TrueColor)
        .with_key_release_events(true);
    let mut terminal = Terminal::new(backend, capabilities)?;
    terminal.enter_mode(config.terminal)?;
    vnce_runtime::run_with(game, config, terminal, driver)
}

/// Games on Android: the app's entry point hands its `AndroidApp` to [`android::run`].
///
/// ```ignore
/// use vnce_window::android::AndroidApp;
///
/// #[unsafe(no_mangle)]
/// fn android_main(app: AndroidApp) {
///     let mut game = MyGame::new();
///     let _ = vnce_window::android::run(app, &mut game, RunConfig::default(), &WindowOptions::default());
/// }
/// ```
///
/// The window fills the screen; rotating the phone or showing the keyboard arrives as a
/// resize. While the app is in the background nothing is drawn, and the GPU surface is
/// made again when it comes back.
#[cfg(target_os = "android")]
pub mod android {
    use vnce_runtime::{Game, RunConfig, RunError};
    use winit::event_loop::EventLoop;
    use winit::platform::android::EventLoopBuilderExtAndroid;
    pub use winit::platform::android::activity::AndroidApp;

    use crate::{WindowBackend, WindowDriver, WindowError, WindowOptions};

    /// Opens the app's window. See [`crate::open`].
    ///
    /// # Errors
    ///
    /// Returns an error when the event loop or the GPU surface cannot be made.
    pub fn open(
        app: AndroidApp,
        options: &WindowOptions,
    ) -> Result<(WindowBackend, WindowDriver), WindowError> {
        let event_loop = EventLoop::builder()
            .with_android_app(app)
            .build()
            .map_err(|e| WindowError(e.to_string()))?;
        crate::window::open_with(event_loop, options)
    }

    /// Runs `game` in the app's window until it quits. See [`crate::run`].
    ///
    /// # Errors
    ///
    /// Returns an error if the configuration is invalid or the window cannot be opened.
    pub fn run<G: Game>(
        app: AndroidApp,
        game: &mut G,
        config: RunConfig,
        options: &WindowOptions,
    ) -> Result<(), RunError> {
        let (backend, driver) = open(app, options).map_err(std::io::Error::from)?;
        crate::run_in(backend, driver, game, config)
    }
}
