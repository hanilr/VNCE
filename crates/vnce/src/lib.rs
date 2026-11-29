//! # `vnce`
//!
//! The Variation CLI Engine: a library for building graphics, animations and
//! games in the terminal, rendered on the CPU or the GPU.
//!
//! Start with the tutorial (`docs/tutorial` in the repository,
//! <https://github.com/hanilr/VNCE/tree/main/docs/tutorial>): from a first window to
//! sprites, worlds, menus, sound, the GPU, 3D, a game in its own window, gamepads and
//! text in every language. The front page (`docs/index.md`) lists the examples.
//!
//! ```no_run
//! use vnce::prelude::*;
//!
//! struct Hello;
//!
//! impl Game for Hello {
//!     fn update(&mut self, ctx: &mut Context) {
//!         if ctx.input().was_pressed(KeyCode::Char('q')) {
//!             ctx.quit();
//!         }
//!     }
//!
//!     fn render(&mut self, _ctx: &Context, frame: &mut Frame<'_>) {
//!         let style = Style::new().fg(Color::rgb(255, 210, 110));
//!         frame.buffer_mut().set_string(2, 1, "Hello! (q quits)", style);
//!     }
//! }
//!
//! fn main() -> Result<(), RunError> {
//!     vnce::run(&mut Hello, RunConfig::default())
//! }
//! ```
//!
//! [`prelude`] has what almost every game uses; the modules below have everything, one
//! per part of the engine ([`core`], [`term`], [`runtime`], [`raster`], [`ui`], [`game`],
//! [`assets`], and with their features `gpu`, `audio` and `window`).
//!
//! This crate is part of the **Variation** ecosystem.
//!
//! The API is stable: it follows Semantic Versioning from 1.0.0 on (see `docs/STABILITY.md`).

// docs.rs shows which feature each item needs.
#![cfg_attr(docsrs, feature(doc_cfg))]

/// Core types: geometry, colors, styles, cells and buffers.
#[doc(inline)]
pub use vnce_core as core;

/// Terminal output, double-buffered rendering and terminal backends.
#[doc(inline)]
pub use vnce_term as term;

/// The game loop: fixed-timestep updates, frame limiting, input state and the `Game` trait.
#[doc(inline)]
pub use vnce_runtime as runtime;

/// Pixel graphics: canvas, blending, drawing primitives and pixel-to-cell conversion.
#[doc(inline)]
pub use vnce_raster as raster;

/// GPU rendering with `wgpu`: render targets read back into canvases, full-screen shaders
/// and meshes. Requires the `gpu` feature.
#[cfg(feature = "gpu")]
#[doc(inline)]
pub use vnce_gpu as gpu;

/// Widgets for games and graphics applications: layout, text, blocks, gauges, lists and an
/// FPS overlay. Enabled by default (feature `ui`).
#[cfg(feature = "ui")]
#[doc(inline)]
pub use vnce_ui as ui;

/// Game building blocks: key bindings, collision, sprites and animation, tile maps,
/// camera, scenes and timers. Enabled by default (feature `game`).
#[cfg(feature = "game")]
#[doc(inline)]
pub use vnce_game as game;

/// Assets by name: pictures, sounds and text loaded once and shared, from a folder, a pack
/// file or the binary, with hot reload. Enabled by default (feature `assets`).
#[cfg(feature = "assets")]
#[doc(inline)]
pub use vnce_assets as assets;

/// Sound: a mixer, WAV (and OGG with the `ogg` feature) decoding, sound effects and tunes
/// generated in code, and playback on the default device. Requires the `audio` feature.
#[cfg(feature = "audio")]
#[doc(inline)]
pub use vnce_audio as audio;

/// A native window: the same games in their own window, cells and images drawn on the
/// GPU. Requires the `window` feature.
#[cfg(feature = "window")]
#[doc(inline)]
pub use vnce_window as window;

/// What almost every game uses, in one import: `use vnce::prelude::*;`.
///
/// The game loop ([`Game`](crate::runtime::Game), [`Context`](crate::runtime::Context),
/// [`RunConfig`](crate::runtime::RunConfig), [`run`]), drawing
/// ([`Frame`](crate::term::Frame), [`Style`](crate::core::Style),
/// [`Color`](crate::core::Color), [`Canvas`](crate::raster::Canvas),
/// [`Rgba`](crate::raster::Rgba)), input ([`KeyCode`](crate::term::KeyCode),
/// [`Event`](crate::term::Event), [`MouseButton`](crate::term::MouseButton),
/// [`GamepadButton`](crate::term::GamepadButton)) and, with their features, the most used
/// widgets and game building blocks. Everything else is in the modules of the crate root.
pub mod prelude {
    pub use crate::core::{Color, Modifiers, Position, Rect, Size, Style};
    pub use crate::raster::{BlendMode, Canvas, PixelMode, Rgba};
    pub use crate::run;
    pub use crate::runtime::{Context, FpsLimit, Game, InputState, RunConfig, RunError};
    pub use crate::term::{
        Event, Frame, GamepadAxis, GamepadButton, GraphicsMode, KeyCode, KeyEvent, KeyEventKind,
        KeyModifiers, MouseButton, MouseEventKind,
    };

    #[cfg(feature = "game")]
    pub use crate::game::{
        Aabb, ActionMap, Animation, Animator, Camera, Rng, Scene, SceneStack, SpriteSheet, TileMap,
        Tileset, Timer, Transition, Tween,
    };

    #[cfg(feature = "ui")]
    pub use crate::ui::{
        Alignment, Block, Borders, Constraint, Direction, Layout, Line, Paragraph, Span,
        StatefulWidget, Text, Widget,
    };

    #[cfg(feature = "assets")]
    pub use crate::assets::Assets;

    #[cfg(feature = "audio")]
    pub use crate::audio::{Audio, Sound, Synth};
}

/// Runs `game` until it quits: in a native window when the program was built with the
/// `window` feature, otherwise (and with `--terminal` on the command line or
/// `VNCE_TERMINAL=1`) in the terminal. The window is titled after the program; use
/// [`window::run`] for more control.
///
/// # Errors
///
/// Returns an error if the configuration is invalid, or the terminal or the window
/// cannot be used.
pub fn run<G: vnce_runtime::Game>(
    game: &mut G,
    config: vnce_runtime::RunConfig,
) -> Result<(), vnce_runtime::RunError> {
    #[cfg(feature = "window")]
    if !wants_terminal() {
        let title = std::env::current_exe()
            .ok()
            .and_then(|path| path.file_stem().map(|s| s.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "vnce".to_owned());
        return vnce_window::run(game, config, &vnce_window::WindowOptions::titled(title));
    }
    vnce_runtime::run(game, config)
}

/// Games on Android phones and tablets (with the `window` feature, for Android targets).
///
/// The app's entry point hands its `AndroidApp` to [`android::run`]: save files go to the
/// app's own folder, and the game fills the screen.
///
/// ```ignore
/// use vnce::android::AndroidApp;
///
/// #[unsafe(no_mangle)]
/// fn android_main(app: AndroidApp) {
///     let _ = vnce::android::run(app, &mut MyGame::new(), vnce::runtime::RunConfig::default());
/// }
/// ```
#[cfg(all(target_os = "android", feature = "window"))]
pub mod android {
    pub use vnce_window::android::AndroidApp;

    /// Runs `game` in the app's window until it quits, with save files in the app's
    /// folder.
    ///
    /// # Errors
    ///
    /// Returns an error if the configuration is invalid or the window cannot be opened.
    pub fn run<G: vnce_runtime::Game>(
        app: AndroidApp,
        game: &mut G,
        config: vnce_runtime::RunConfig,
    ) -> Result<(), vnce_runtime::RunError> {
        #[cfg(feature = "game")]
        if let Some(folder) = app.internal_data_path() {
            vnce_game::set_data_root(folder);
        }
        vnce_window::android::run(app, game, config, &vnce_window::WindowOptions::default())
    }
}

/// Whether the terminal was asked for instead of the window.
#[cfg(feature = "window")]
fn wants_terminal() -> bool {
    std::env::args().any(|arg| arg == "--terminal")
        || std::env::var("VNCE_TERMINAL").is_ok_and(|v| !v.is_empty() && v != "0")
}

/// The tutorial in `docs/tutorial`: every code block in it is compiled (and, unless marked
/// `no_run`, run) by `cargo test --doc -p vnce`. It uses the default features (`game`,
/// `ui`, `assets`), so it is only compiled with them.
#[cfg(all(doctest, feature = "game", feature = "ui", feature = "assets"))]
mod tutorial {
    #[doc = include_str!("../../../docs/tutorial/README.md")]
    mod readme {}
    #[doc = include_str!("../../../docs/tutorial/01-first-window.md")]
    mod first_window {}
    #[doc = include_str!("../../../docs/tutorial/02-game-loop-and-input.md")]
    mod game_loop_and_input {}
    #[doc = include_str!("../../../docs/tutorial/03-pixel-graphics.md")]
    mod pixel_graphics {}
    #[doc = include_str!("../../../docs/tutorial/04-sprites-and-animation.md")]
    mod sprites_and_animation {}
    #[doc = include_str!("../../../docs/tutorial/05-tilemaps-camera-collision.md")]
    mod tilemaps_camera_collision {}
    #[doc = include_str!("../../../docs/tutorial/06-scenes-and-ui.md")]
    mod scenes_and_ui {}
    #[cfg(feature = "audio")]
    #[doc = include_str!("../../../docs/tutorial/07-sound.md")]
    mod sound {}
    #[doc = include_str!("../../../docs/tutorial/08-performance.md")]
    mod performance {}
    #[cfg(feature = "gpu")]
    #[doc = include_str!("../../../docs/tutorial/09-gpu.md")]
    mod gpu {}
    #[cfg(feature = "gpu")]
    #[doc = include_str!("../../../docs/tutorial/10-3d.md")]
    mod three_d {}
    #[cfg(feature = "window")]
    #[doc = include_str!("../../../docs/tutorial/11-window.md")]
    mod window {}
    #[doc = include_str!("../../../docs/tutorial/12-gamepads-and-mouse-look.md")]
    mod gamepads_and_mouse_look {}
    #[cfg(feature = "ttf")]
    #[doc = include_str!("../../../docs/tutorial/13-every-language.md")]
    mod every_language {}
}
