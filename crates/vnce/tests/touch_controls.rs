//! On-screen controls drive a game's gamepad bindings through the real game loop.

#![cfg(all(feature = "game", feature = "ui"))]

use std::time::Duration;

use vnce::vnce_core::Rect;
use vnce::vnce_game::ActionMap;
use vnce::vnce_runtime::{Context, Game, RunConfig, ScriptedDriver, run_with};
use vnce::vnce_term::{
    Capabilities, Event, Frame, GamepadButton, KeyCode, KeyEvent, KeyEventKind, KeyModifiers,
    Terminal, TestBackend, TouchEvent, TouchPhase,
};
use vnce::vnce_ui::{TouchControls, Widget};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Left,
    Jump,
}

struct Game1 {
    controls: ActionMap<Action>,
    touch: TouchControls,
    moved_left: u32,
    jumps: u32,
}

impl Game for Game1 {
    fn update(&mut self, ctx: &mut Context) {
        let area = Rect::from(ctx.size());
        let fingers: Vec<_> = ctx.input().touches().map(|touch| touch.cell).collect();
        for event in self.touch.update(area, fingers) {
            ctx.feed_event(&event);
        }
        if self.controls.is_down(Action::Left, ctx.input()) {
            self.moved_left += 1;
        }
        if self.controls.was_pressed(Action::Jump, ctx.input()) {
            self.jumps += 1;
        }
    }

    fn render(&mut self, _ctx: &Context, frame: &mut Frame<'_>) {
        let area = frame.area();
        self.touch.render(area, frame.buffer_mut());
    }
}

#[test]
fn fingers_on_the_controls_press_the_bound_actions() {
    let mut game = Game1 {
        controls: ActionMap::new()
            .bind(Action::Left, KeyCode::Left)
            .bind(Action::Left, GamepadButton::DPadLeft)
            .bind(Action::Jump, GamepadButton::South),
        touch: TouchControls::new().button(GamepadButton::South, "A"),
        moved_left: 0,
        jumps: 0,
    };
    let mut driver = ScriptedDriver::new();
    let touch =
        |id, phase, column, row| Event::Touch(TouchEvent::new(id, phase, column, row, (0, 0)));
    // 60 × 20 cells: the d-pad's left key is at the bottom left, "A" at the bottom right.
    driver.push_event(
        Duration::from_millis(100),
        touch(1, TouchPhase::Started, 2, 15),
    );
    driver.push_event(
        Duration::from_millis(400),
        touch(1, TouchPhase::Ended, 2, 15),
    );
    driver.push_event(
        Duration::from_millis(500),
        touch(2, TouchPhase::Started, 55, 17),
    );
    driver.push_event(
        Duration::from_millis(600),
        touch(2, TouchPhase::Ended, 55, 17),
    );
    driver.push_event(
        Duration::from_millis(800),
        Event::Key(KeyEvent {
            code: KeyCode::Char('c'),
            modifiers: KeyModifiers::CONTROL,
            kind: KeyEventKind::Press,
        }),
    );
    let terminal =
        Terminal::new(TestBackend::new(60, 20), Capabilities::default()).expect("terminal");
    run_with(&mut game, RunConfig::default(), terminal, driver).expect("the game runs");
    // Held for about 300 ms at 60 updates per second.
    assert!((10..=25).contains(&game.moved_left), "{}", game.moved_left);
    assert_eq!(game.jumps, 1);
}
