//! Cascade: the falling-block showcase of vnce. Gems of three, four and five cells fall
//! into a 12 × 22 well; fill rows to clear them, up to five at once for a cascade.
//!
//! The game was first written by another AI agent with nothing but the published
//! `vnce = "1"` crate, as a test of how easy the engine is to pick up, and then given its
//! own pieces, well and look.
//!
//! Run with:
//!
//! ```sh
//! cargo run --release --example cascade
//! cargo run --release --example cascade --features gpu,audio,window   # GPU, sound, window
//! ```
//!
//! With the `gpu` feature a fragment shader paints the cave light behind the well (the
//! CPU runs the same formula without a GPU); `V` switches between the two.
//!
//! With the `window` feature the game opens in its own resizable GPU window (F11 or
//! Alt+Enter switches fullscreen; `--terminal` or `VNCE_TERMINAL=1` keeps the classic
//! terminal mode). Arrows / WASD move, Up or X rotates, Z rotates the other way,
//! Space drops, C holds, + and - zoom the board, O opens the settings and P pauses. Q
//! returns to the menu (on the title screen it quits).

// Board coordinates convert freely between `usize`, `i32` and `u16`; every value stays far
// inside the target ranges.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "board coordinates are small"
)]
// Drawing code reads best with its usual names (x, y, r, g, b).
#![allow(clippy::many_single_char_names, reason = "coordinate and color names")]

mod backdrop;
mod game;
mod sound;
mod ui;

use vnce::prelude::*;

use crate::backdrop::Backdrop;
use crate::game::{CLEAR_TIME, Cascade, Mode};
use crate::sound::SoundBoard;

/// The VNCE game: all state and rules live in [`Cascade`], all drawing in [`ui`], and all
/// audio in [`SoundBoard`].
struct App {
    game: Cascade,
    sound: SoundBoard,
    /// The cave light behind the well, painted on the GPU or the CPU.
    backdrop: Backdrop,
}

impl Game for App {
    fn update(&mut self, ctx: &mut Context) {
        let input = ctx.input();

        // Keep the menu in step with F11 / Alt+Enter, which the window backend handles
        // without telling the game.
        if let Some(state) = ctx.window_state() {
            self.game.settings.fullscreen = state.fullscreen;
        }

        // On the title screen, Esc and Q close the program. Everywhere else Q goes back
        // to the menu; the title screen is the only place that quits.
        if self.game.mode == Mode::Title
            && (input.was_pressed(KeyCode::Esc)
                || input.was_pressed(KeyCode::Char('q'))
                || input.was_pressed(KeyCode::Char('Q')))
        {
            ctx.quit();
            return;
        }

        // V switches the backdrop between the GPU and the CPU.
        if input.was_pressed(KeyCode::Char('v')) || input.was_pressed(KeyCode::Char('V')) {
            self.backdrop.toggle();
        }

        let dt = ctx.dt_secs();
        self.game.tick(dt, input);

        // The FULLSCREEN row in the settings asks the window to switch.
        if let Some(fullscreen) = self.game.take_window_action() {
            ctx.set_fullscreen(fullscreen);
        }

        let settings = self.game.settings;
        self.sound.apply(settings.volume.level(), !settings.sound);
        for sfx in self.game.take_sfx() {
            self.sound.play(sfx);
        }
    }

    fn render(&mut self, _ctx: &Context, frame: &mut Frame<'_>) {
        let area = frame.area();
        // Rows being cleared light up the cave for a moment.
        let flash = self
            .game
            .clearing
            .as_ref()
            .map_or(0.0, |clearing| 1.0 - clearing.timer / CLEAR_TIME);
        let renderer = self.backdrop.label();
        let picture = self
            .backdrop
            .picture(area.width, area.height, self.game.time, flash);
        let scenery = ui::Scenery {
            backdrop: Some(picture),
            renderer,
        };
        ui::draw(frame.buffer_mut(), area, &self.game, &scenery);
    }
}

fn main() -> Result<(), RunError> {
    let mut app = App {
        game: Cascade::new(),
        sound: SoundBoard::new(),
        backdrop: Backdrop::new(true),
    };
    // Freeze time when the window loses focus, so an alt-tab does not drop a piece.
    let config = RunConfig::default().with_pause_on_focus_lost(true);

    // `--terminal` (or `VNCE_TERMINAL=1`) keeps the classic terminal mode; otherwise the
    // game opens in its own resizable window, drawn on the GPU.
    #[cfg(feature = "window")]
    if !terminal_requested() {
        use vnce::window::{WindowOptions, WindowSize};

        let options = WindowOptions::titled("Cascade")
            .with_size(WindowSize::Cells(120, 40))
            .with_font_size(18.0)
            .with_fullscreen(app.game.settings.fullscreen);
        return match vnce::window::run(&mut app, config, &options) {
            Ok(()) => Ok(()),
            Err(error) => {
                // A machine without a usable GPU/surface can still play in the terminal.
                eprintln!("window mode unavailable ({error}); falling back to the terminal");
                vnce::runtime::run(&mut app, config)
            }
        };
    }
    vnce::runtime::run(&mut app, config)
}

/// Whether the player asked for the terminal instead of the native window.
#[cfg(feature = "window")]
fn terminal_requested() -> bool {
    std::env::args().any(|arg| arg == "--terminal")
        || std::env::var("VNCE_TERMINAL").is_ok_and(|value| !value.is_empty() && value != "0")
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use vnce::runtime::{ScriptedDriver, run_with};
    use vnce::term::{
        Capabilities, Event, KeyEvent, KeyEventKind, KeyModifiers, Terminal, TestBackend,
    };

    use super::*;

    fn press(code: KeyCode) -> Event {
        Event::Key(KeyEvent::new(code, KeyModifiers::NONE, KeyEventKind::Press))
    }

    fn release(code: KeyCode) -> Event {
        Event::Key(KeyEvent::new(
            code,
            KeyModifiers::NONE,
            KeyEventKind::Release,
        ))
    }

    /// Drives the real game loop on an in-memory terminal: start, move, rotate, hold, drop.
    #[test]
    fn a_scripted_session_plays_and_draws() {
        let mut driver = ScriptedDriver::new();
        driver.push_event(Duration::from_millis(50), press(KeyCode::Enter));
        driver.push_event(Duration::from_millis(300), press(KeyCode::Left));
        driver.push_event(Duration::from_millis(350), press(KeyCode::Up));
        driver.push_event(Duration::from_millis(450), press(KeyCode::Char('c')));
        driver.push_event(Duration::from_millis(700), press(KeyCode::Char('z')));
        driver.push_event(Duration::from_millis(900), press(KeyCode::Char(' ')));
        driver.push_event(
            Duration::from_millis(1100),
            Event::Key(KeyEvent::new(
                KeyCode::Char('c'),
                KeyModifiers::CONTROL,
                KeyEventKind::Press,
            )),
        );

        let capabilities = Capabilities::default().with_key_release_events(true);
        let terminal =
            Terminal::new(TestBackend::new(80, 24), capabilities).expect("the backend has a size");
        let mut app = App {
            game: Cascade::new(),
            sound: SoundBoard::new(),
            backdrop: Backdrop::new(false),
        };
        let config = RunConfig::default().with_pause_on_focus_lost(true);
        run_with(&mut app, config, terminal, driver).expect("the session runs");

        assert_eq!(app.game.mode, Mode::Playing);
        assert_eq!(app.game.lines, 0);
        assert!(app.game.score > 0, "the hard drop scores points");
        assert!(app.game.hold.is_some(), "C put a piece in the hold slot");
    }

    /// The settings screen opens from the title, moves its selection and closes again.
    #[test]
    fn settings_open_and_close() {
        let mut driver = ScriptedDriver::new();
        driver.push_event(Duration::from_millis(50), press(KeyCode::Char('o')));
        driver.push_event(Duration::from_millis(150), press(KeyCode::Down));
        driver.push_event(Duration::from_millis(200), release(KeyCode::Down));
        driver.push_event(Duration::from_millis(250), press(KeyCode::Down));
        driver.push_event(Duration::from_millis(300), release(KeyCode::Down));
        driver.push_event(Duration::from_millis(350), press(KeyCode::Esc));
        driver.push_event(
            Duration::from_millis(500),
            Event::Key(KeyEvent::new(
                KeyCode::Char('c'),
                KeyModifiers::CONTROL,
                KeyEventKind::Press,
            )),
        );

        let capabilities = Capabilities::default().with_key_release_events(true);
        let terminal =
            Terminal::new(TestBackend::new(80, 24), capabilities).expect("the backend has a size");
        let mut app = App {
            game: Cascade::new(),
            sound: SoundBoard::new(),
            backdrop: Backdrop::new(false),
        };
        run_with(&mut app, RunConfig::default(), terminal, driver).expect("the session runs");

        assert_eq!(app.game.mode, Mode::Title);
        assert_eq!(
            app.game.settings_row, 2,
            "the settings screen took the Down keys"
        );
    }

    /// Q on the title screen quits, which is how the program exits.
    #[test]
    fn q_on_the_title_screen_quits() {
        let mut driver = ScriptedDriver::new();
        driver.push_event(Duration::from_millis(50), press(KeyCode::Char('q')));

        let capabilities = Capabilities::default().with_key_release_events(true);
        let terminal =
            Terminal::new(TestBackend::new(80, 24), capabilities).expect("the backend has a size");
        let mut app = App {
            game: Cascade::new(),
            sound: SoundBoard::new(),
            backdrop: Backdrop::new(false),
        };
        run_with(&mut app, RunConfig::default(), terminal, driver).expect("the session runs");
        assert_eq!(app.game.mode, Mode::Title);
    }
}
