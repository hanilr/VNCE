//! A small game for phones: move a square with the on-screen d-pad, change its color with
//! the button, or tap where it should go. A template for games of your own: Android calls
//! `android_main`, which runs the game in the app's window (see `docs/SHIPPING-GAMES.md`,
//! "Phones and tablets").
//!
//! On the desktop, `cargo run --example desktop` runs the same game in a window or a
//! terminal, with the keyboard and the mouse.

use vnce::vnce_core::{Color, Rect, Style};
use vnce::vnce_game::ActionMap;
use vnce::vnce_runtime::{Context, Game};
use vnce::vnce_term::input::MouseButton;
use vnce::vnce_term::{Frame, GamepadButton, KeyCode};
use vnce::vnce_ui::{TouchControls, Widget};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Left,
    Right,
    Up,
    Down,
    Paint,
}

/// The game: a square on a field of cells.
pub struct Demo {
    controls: ActionMap<Action>,
    touch: TouchControls,
    x: u16,
    y: u16,
    color: usize,
}

const COLORS: [Color; 4] = [
    Color::Rgb(240, 200, 90),
    Color::Rgb(90, 200, 240),
    Color::Rgb(240, 110, 120),
    Color::Rgb(130, 220, 120),
];

impl Default for Demo {
    fn default() -> Self {
        Self::new()
    }
}

impl Demo {
    /// A new game.
    #[must_use]
    pub fn new() -> Self {
        Self {
            controls: ActionMap::new()
                .bind(Action::Left, KeyCode::Left)
                .bind(Action::Left, GamepadButton::DPadLeft)
                .bind(Action::Right, KeyCode::Right)
                .bind(Action::Right, GamepadButton::DPadRight)
                .bind(Action::Up, KeyCode::Up)
                .bind(Action::Up, GamepadButton::DPadUp)
                .bind(Action::Down, KeyCode::Down)
                .bind(Action::Down, GamepadButton::DPadDown)
                .bind(Action::Paint, ' ')
                .bind(Action::Paint, GamepadButton::South),
            touch: TouchControls::new().button(GamepadButton::South, "Paint"),
            x: 4,
            y: 3,
            color: 0,
        }
    }
}

impl Game for Demo {
    fn update(&mut self, ctx: &mut Context) {
        // The on-screen controls act as a gamepad: the bindings above work by touch.
        let area = Rect::from(ctx.size());
        let fingers: Vec<_> = ctx.input().touches().map(|touch| touch.cell).collect();
        for event in self.touch.update(area, fingers) {
            ctx.feed_event(&event);
        }
        let input = ctx.input();
        let size = ctx.size();
        let held = |action| self.controls.is_down(action, input);
        if held(Action::Left) {
            self.x = self.x.saturating_sub(1);
        }
        if held(Action::Right) {
            self.x = (self.x + 1).min(size.width.saturating_sub(2));
        }
        if held(Action::Up) {
            self.y = self.y.saturating_sub(1).max(1);
        }
        if held(Action::Down) {
            self.y = (self.y + 1).min(size.height.saturating_sub(2));
        }
        if self.controls.was_pressed(Action::Paint, input) {
            self.color = (self.color + 1) % COLORS.len();
        }
        // A tap (or a click) away from the controls moves the square there.
        let tapped =
            input.was_mouse_pressed(MouseButton::Left) && !self.touch.is_held(GamepadButton::South);
        if let Some(at) = input.mouse_position().filter(|_| tapped) {
            (self.x, self.y) = (at.x, at.y.max(1));
        }
    }

    fn render(&mut self, ctx: &Context, frame: &mut Frame<'_>) {
        let size = ctx.size();
        let buffer = frame.buffer_mut();
        buffer.set_string(
            1,
            0,
            "vnce on a phone: d-pad, Paint, or tap",
            Style::new().bold(),
        );
        let square = Style::new().bg(COLORS[self.color]);
        buffer.set_style(Rect::new(self.x, self.y, 2, 1), square);
        self.touch.render(Rect::from(size), buffer);
    }
}

/// The app's entry point on Android.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: vnce::android::AndroidApp) {
    let config = vnce::vnce_runtime::RunConfig {
        update_rate: 15,
        ..vnce::vnce_runtime::RunConfig::default()
    };
    let _ = vnce::android::run(app, &mut Demo::new(), config);
}
