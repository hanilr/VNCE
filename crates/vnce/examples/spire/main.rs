//! Spire: the platformer showcase of vnce. A young wizard has been locked in a tower; run
//! through its lowest hall, past slimes, imps in spiked helmets and spike pits, and out
//! of the gate before the alarm bell rings.
//!
//! Stomp slimes; imps can only be stopped with a spell, and every spell uses one mana
//! spark. Strike rune stones from below for sparks or a ward potion, which takes one hit.
//! Cracked stones break when struck.
//!
//! The game began as a test of how easy the engine is to pick up: another AI agent wrote
//! a platformer with nothing but the published `vnce = "1"` crate. It was then given its
//! own story, hero, enemies, level, art and music.
//!
//! Run with:
//!
//! ```sh
//! cargo run --release --example spire
//! cargo run --release --example spire --features gpu,audio,window   # GPU, sound, window
//! ```
//!
//! With the `gpu` feature a fragment shader paints the tower's far wall with moonbeams,
//! drifting dust and torch light; without a GPU the CPU draws the plain wall.
//!
//! `←→` / `AD`: move · `X` / `J`: run · `Space` / `↑` / `W`: jump · `C` / `K`: spell ·
//! `P` / `Esc`: pause · `G`: display method · `V`: GPU / CPU wall · `Q`: quit.

// Game code converts freely between pixels, tiles and floats; every value stays far inside
// the target ranges.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "pixel and tile coordinates are small"
)]
// Drawing code reads best with its usual names (x, y, w, h).
#![allow(clippy::many_single_char_names, reason = "geometry names")]

mod art;
mod audio;
mod level;
mod play;
mod visuals;

use std::cell::RefCell;
use std::time::Duration;

use vnce::core::{Color, Rect, Style};
use vnce::game::{ActionMap, Binding, SaveFile, Scene, SceneStack, Transition};
use vnce::raster::Canvas;
use vnce::runtime::{Context, RunConfig, RunError};
use vnce::term::{Frame, GamepadAxis, GamepadButton, GraphicsMode, KeyCode};
use vnce::ui::{Alignment, Block, BorderType, Clear, Line, Padding, Paragraph, Widget};

use crate::art::{TILE, draw_banners, draw_torch};
use crate::audio::{Sfx, Sounds};
use crate::play::Play;
use crate::visuals::Visuals;

/// What the player can do; keys and gamepad buttons are bound to these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Left,
    Right,
    Jump,
    Sprint,
    Cast,
    Pause,
    Confirm,
    Quit,
    Method,
    Gpu,
}

fn controls() -> ActionMap<Action> {
    ActionMap::new()
        .bind(Action::Left, KeyCode::Left)
        .bind(Action::Left, 'a')
        .bind(Action::Right, KeyCode::Right)
        .bind(Action::Right, 'd')
        .bind(Action::Jump, ' ')
        .bind(Action::Jump, KeyCode::Up)
        .bind(Action::Jump, 'w')
        .bind(Action::Sprint, 'x')
        .bind(Action::Sprint, 'j')
        .bind(Action::Cast, 'c')
        .bind(Action::Cast, 'k')
        .bind(Action::Pause, 'p')
        .bind(Action::Pause, KeyCode::Esc)
        .bind(Action::Confirm, KeyCode::Enter)
        .bind(Action::Confirm, ' ')
        .bind(Action::Quit, 'q')
        .bind(Action::Method, 'g')
        .bind(Action::Gpu, 'v')
        .bind(Action::Left, GamepadButton::DPadLeft)
        .bind(Action::Left, Binding::stick(GamepadAxis::LeftX, false))
        .bind(Action::Right, GamepadButton::DPadRight)
        .bind(Action::Right, Binding::stick(GamepadAxis::LeftX, true))
        .bind(Action::Jump, GamepadButton::South)
        .bind(Action::Sprint, GamepadButton::West)
        .bind(Action::Cast, GamepadButton::East)
        .bind(Action::Pause, GamepadButton::Start)
        .bind(Action::Confirm, GamepadButton::South)
}

/// What every scene shares: controls, display methods, records and sound.
pub(crate) struct Shared {
    controls: ActionMap<Action>,
    modes: Vec<GraphicsMode>,
    best_score: u32,
    best_time: Option<Duration>,
    sounds: Sounds,
    save: SaveFile,
    /// The far wall, painted on the GPU or the CPU; scenes draw through `&Shared`.
    visuals: RefCell<Visuals>,
}

impl Shared {
    fn new(save: SaveFile, sound: bool, gpu: bool) -> Self {
        let best_score = save.get_or("best_score", 0);
        let best_time = save.get::<u64>("best_time_ms").map(Duration::from_millis);
        Self {
            controls: controls(),
            modes: Vec::new(),
            best_score,
            best_time,
            sounds: Sounds::new(sound),
            save,
            visuals: RefCell::new(Visuals::new(gpu)),
        }
    }

    /// `G` changes the display method and `V` switches the wall between GPU and CPU.
    fn display_keys(&self, ctx: &Context) {
        if self.controls.was_pressed(Action::Method, ctx.input()) {
            cycle_method(self, ctx);
        }
        if self.controls.was_pressed(Action::Gpu, ctx.input()) {
            self.visuals.borrow_mut().toggle();
        }
    }

    /// Which processor paints the wall.
    fn renderer(&self) -> &'static str {
        self.visuals.borrow().label()
    }

    /// Keeps a new best score (and escape time) and writes the save file.
    fn record(&mut self, score: u32, time: Option<Duration>) {
        self.best_score = self.best_score.max(score);
        if let Some(time) = time {
            if self.best_time.is_none_or(|best| time < best) {
                self.best_time = Some(time);
            }
        }
        self.save.set("best_score", self.best_score);
        if let Some(best) = self.best_time {
            self.save.set("best_time_ms", best.as_millis());
        }
        let _ = self.save.save();
    }
}

// ---------------------------------------------------------------------------------------
// View & UI helpers
// ---------------------------------------------------------------------------------------

/// The picture area (between the status and help lines) and the size of the world view
/// in pixels: always 15 tiles tall, as wide as the area allows.
fn view(ctx: &Context, frame: &Frame<'_>) -> (Rect, u32, u32) {
    let size = ctx.size();
    let area = Rect::new(0, 1, size.width, size.height.saturating_sub(2));
    let (width, height) = frame.image_pixel_size(area);
    if width == 0 || height == 0 {
        return (area, 0, 0);
    }
    let scale = (height / (TILE * 15)).max(1);
    let view_height = (height / scale).max(1);
    let view_width =
        ((width as f32 * frame.image_pixel_aspect() / scale as f32).round() as u32).max(1);
    (area, view_width, view_height)
}

/// Draws the world view into the area, scaled to fill it.
fn present(frame: &mut Frame<'_>, area: Rect, canvas: &Canvas) {
    let (width, height) = frame.image_pixel_size(area);
    if (width, height) == (canvas.width(), canvas.height()) || width == 0 || height == 0 {
        frame.draw_image(area, canvas);
        return;
    }
    let columns: Vec<usize> = (0..width)
        .map(|x| (u64::from(x) * u64::from(canvas.width()) / u64::from(width)) as usize)
        .collect();
    let source = canvas.pixels();
    let stride = canvas.width() as usize;
    let mut pixels = Vec::with_capacity(width as usize * height as usize);
    for y in 0..height {
        let row = (u64::from(y) * u64::from(canvas.height()) / u64::from(height)) as usize;
        let line = &source[row * stride..(row + 1) * stride];
        pixels.extend(columns.iter().map(|&x| line[x]));
    }
    match Canvas::from_pixels(width, height, pixels) {
        Some(big) => frame.draw_image(area, &big),
        None => frame.draw_image(area, canvas),
    }
}

fn status_line(frame: &mut Frame<'_>, text: &str) {
    let width = frame.area().width;
    let style = Style::new()
        .fg(Color::rgb(236, 232, 255))
        .bg(Color::rgb(30, 22, 52));
    let buffer = frame.buffer_mut();
    buffer.set_style(Rect::new(0, 0, width, 1), style);
    buffer.set_string(0, 0, text, style.bold());
}

fn help_line(frame: &mut Frame<'_>, text: &str) {
    let y = frame.area().height.saturating_sub(1);
    frame
        .buffer_mut()
        .set_string(0, y, text, Style::new().dim());
}

/// Switches to the next display method (`G`).
fn cycle_method(shared: &Shared, ctx: &Context) {
    if shared.modes.is_empty() {
        return;
    }
    let current = ctx.graphics_mode();
    let index = shared
        .modes
        .iter()
        .position(|&mode| mode == current)
        .unwrap_or(0);
    ctx.set_graphics_mode(shared.modes[(index + 1) % shared.modes.len()]);
}

fn popup(frame: &mut Frame<'_>, title: &str, lines: Vec<Line<'_>>, accent: Color) {
    let width = 50.min(frame.area().width.saturating_sub(2)).max(20);
    let height = (lines.len() as u16 + 4).min(frame.area().height.saturating_sub(2));
    let area = frame.area().centered(width, height);
    let buffer = frame.buffer_mut();
    Clear.render(area, buffer);
    Paragraph::new(lines)
        .alignment(Alignment::Center)
        .style(Style::new().bg(Color::rgb(26, 20, 44)))
        .block(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(Style::new().fg(accent))
                .title(Line::from(format!(" {title} ")).centered())
                .padding(Padding::vertical(1)),
        )
        .render(area, buffer);
}

// ---------------------------------------------------------------------------------------
// Title, pause, victory and game over
// ---------------------------------------------------------------------------------------

/// The title screen.
struct Title {
    time: f32,
}

impl Scene<Shared> for Title {
    fn start(&mut self, shared: &mut Shared, ctx: &mut Context) {
        shared.sounds.music(false);
        if shared.modes.is_empty() {
            shared.modes = GraphicsMode::available(ctx.terminal_info(), &ctx.capabilities());
            if let Some(&cells) = shared.modes.iter().find(|mode| !mode.is_protocol()) {
                ctx.set_graphics_mode(cells);
            }
        }
    }

    fn update(&mut self, shared: &mut Shared, ctx: &mut Context) -> Transition<Shared> {
        self.time += ctx.dt_secs();
        shared.display_keys(ctx);
        let input = ctx.input();
        if shared.controls.was_pressed(Action::Quit, input) {
            return Transition::Quit;
        }
        if shared.controls.was_pressed(Action::Confirm, input) {
            shared.sounds.play(Sfx::Blip);
            return Transition::switch(Play::new(3, 0, 3));
        }
        Transition::None
    }

    fn render(&mut self, shared: &Shared, ctx: &Context, frame: &mut Frame<'_>) {
        let (area, width, height) = view(ctx, frame);
        if width > 0 {
            let offset = ((self.time * 20.0) as i32, 0);
            let mut canvas = shared
                .visuals
                .borrow_mut()
                .wall(width, height, offset, self.time, &[])
                .clone();
            draw_banners(&mut canvas, offset, self.time);
            let spacing = 96;
            let shift = offset.0.rem_euclid(spacing);
            for index in 0..=(width as i32 / spacing + 1) {
                let x = index * spacing - shift + 40;
                draw_torch(&mut canvas, x, 70, self.time, index as f32);
            }
            present(frame, area, &canvas);
        }
        status_line(frame, " SPIRE · THE WIZARD'S ESCAPE");
        let best = match shared.best_time {
            Some(best) => format!(
                "Best score {:06} · Best escape {:.1}s",
                shared.best_score,
                best.as_secs_f32()
            ),
            None => format!("Best score {:06}", shared.best_score),
        };
        popup(
            frame,
            "SPIRE",
            vec![
                Line::from("Locked in the tower, a young wizard runs"),
                Line::from("for the gate. Stomp slimes, cast at imps,"),
                Line::from("strike rune stones and mind the spikes!"),
                Line::from(""),
                Line::from("Enter / Space: start · Q: quit"),
                Line::from(best),
                Line::from(format!("Wall: {} · V switches", shared.renderer())),
            ],
            Color::rgb(110, 236, 226),
        );
        help_line(
            frame,
            " ←→/AD: Move · X: Run · Space/↑/W: Jump · C/K: Spell · G: Mode · V: GPU",
        );
    }
}

/// The pause menu, drawn over the hall.
struct Pause;

impl Scene<Shared> for Pause {
    fn update(&mut self, shared: &mut Shared, ctx: &mut Context) -> Transition<Shared> {
        let input = ctx.input();
        if shared.controls.was_pressed(Action::Quit, input) {
            return Transition::switch(Title { time: 0.0 });
        }
        if shared.controls.was_pressed(Action::Pause, input)
            || shared.controls.was_pressed(Action::Confirm, input)
        {
            shared.sounds.play(Sfx::Blip);
            return Transition::Pop;
        }
        Transition::None
    }

    fn render(&mut self, _shared: &Shared, _ctx: &Context, frame: &mut Frame<'_>) {
        popup(
            frame,
            "PAUSED",
            vec![
                Line::from("P / Enter: resume"),
                Line::from("Q: back to the title"),
            ],
            Color::rgb(200, 110, 250),
        );
    }

    fn is_overlay(&self) -> bool {
        true
    }
}

/// The wizard got out.
struct Victory {
    score: u32,
    time: Duration,
}

impl Scene<Shared> for Victory {
    fn update(&mut self, shared: &mut Shared, ctx: &mut Context) -> Transition<Shared> {
        let input = ctx.input();
        if shared.controls.was_pressed(Action::Confirm, input) {
            shared.sounds.play(Sfx::Blip);
            return Transition::switch(Play::new(3, 0, 3));
        }
        if shared.controls.was_pressed(Action::Quit, input) {
            return Transition::switch(Title { time: 0.0 });
        }
        Transition::None
    }

    fn render(&mut self, shared: &Shared, _ctx: &Context, frame: &mut Frame<'_>) {
        status_line(frame, " SPIRE · ESCAPED!");
        let best = shared.best_time.map_or(0.0, |best| best.as_secs_f32());
        popup(
            frame,
            "FREE AT LAST",
            vec![
                Line::from("The gate opens onto the night."),
                Line::from(format!(
                    "Score {:06} (best {:06})",
                    self.score, shared.best_score
                )),
                Line::from(format!(
                    "Time {:.1}s (best {best:.1}s)",
                    self.time.as_secs_f32()
                )),
                Line::from(""),
                Line::from("Enter / Space: again · Q: title"),
            ],
            Color::rgb(250, 210, 90),
        );
    }
}

/// Every try is used up.
struct GameOver {
    score: u32,
}

impl Scene<Shared> for GameOver {
    fn update(&mut self, shared: &mut Shared, ctx: &mut Context) -> Transition<Shared> {
        let input = ctx.input();
        if shared.controls.was_pressed(Action::Confirm, input) {
            shared.sounds.play(Sfx::Blip);
            return Transition::switch(Play::new(3, 0, 3));
        }
        if shared.controls.was_pressed(Action::Quit, input) {
            return Transition::switch(Title { time: 0.0 });
        }
        Transition::None
    }

    fn render(&mut self, _shared: &Shared, _ctx: &Context, frame: &mut Frame<'_>) {
        status_line(frame, " SPIRE · CAUGHT");
        popup(
            frame,
            "CAUGHT",
            vec![
                Line::from("The guards lead the wizard back up."),
                Line::from(format!("Score {:06}", self.score)),
                Line::from(""),
                Line::from("Enter / Space: try again · Q: title"),
            ],
            Color::rgb(240, 90, 110),
        );
    }
}

fn main() -> Result<(), RunError> {
    let shared = Shared::new(SaveFile::open("vnce-spire"), true, true);
    let mut scenes = SceneStack::new(Title { time: 0.0 }, shared);
    vnce::run(&mut scenes, RunConfig::default())
}

#[cfg(test)]
mod tests {
    use vnce::runtime::{ScriptedDriver, run_with};
    use vnce::term::{
        Capabilities, Event, KeyEvent, KeyEventKind, KeyModifiers, Terminal, TestBackend,
    };

    use super::*;

    fn press(driver: &mut ScriptedDriver, at: u64, hold: u64, code: KeyCode) {
        let key = |kind| Event::Key(KeyEvent::new(code, KeyModifiers::NONE, kind));
        driver.push_event(Duration::from_millis(at), key(KeyEventKind::Press));
        driver.push_event(Duration::from_millis(at + hold), key(KeyEventKind::Release));
    }

    #[test]
    fn the_hall_has_everything_it_needs() {
        let level = level::parse();
        assert_eq!(level.map.width() as usize, level::WIDTH);
        assert_eq!(level.map.height() as usize, level::HEIGHT);
        assert!(level.sparks.len() >= 20);
        assert!(
            level
                .enemies
                .iter()
                .any(|e| e.kind == level::EnemyKind::Imp)
        );
        assert!(
            level
                .enemies
                .iter()
                .any(|e| e.kind == level::EnemyKind::Slime)
        );
        assert!(
            level
                .runes
                .values()
                .any(|&gift| gift == level::Gift::Potion)
        );
        assert_eq!(level.torches.len(), 9);
        assert!(
            level.gate.x > level.start.0 + 2000.0,
            "the gate is far away"
        );
        // Every row is as wide as the hall.
        assert!(
            level::text()
                .lines()
                .all(|row| row.chars().count() == level::WIDTH)
        );
    }

    #[test]
    fn a_new_try_starts_clean() {
        let play = Play::new(3, 0, 3);
        assert_eq!((play.lives, play.score, play.mana), (3, 0, 3));
        let (runes, enemies) = play.counts();
        assert!(runes > 0 && enemies > 0);
    }

    /// From the title into the hall: run, jump, cast, pause and resume, on an in-memory
    /// terminal; the game keeps running and the scene stack stays one deep.
    #[test]
    fn smoke_test_title_to_play() {
        let shared = Shared::new(SaveFile::new(), false, false);
        let mut game = SceneStack::new(Title { time: 0.0 }, shared);
        let capabilities = Capabilities::default().with_key_release_events(true);
        let terminal = Terminal::new(TestBackend::new(90, 30), capabilities)
            .expect("the test backend has a size");
        let mut driver = ScriptedDriver::new();
        press(&mut driver, 100, 60, KeyCode::Enter);
        press(&mut driver, 400, 1200, KeyCode::Right);
        press(&mut driver, 700, 200, KeyCode::Char(' '));
        press(&mut driver, 1000, 60, KeyCode::Char('c'));
        press(&mut driver, 1300, 60, KeyCode::Char('c'));
        press(&mut driver, 1800, 60, KeyCode::Char('p'));
        press(&mut driver, 2100, 60, KeyCode::Char('p'));
        press(&mut driver, 2400, 60, KeyCode::Char('g'));
        press(&mut driver, 2600, 60, KeyCode::Char('v'));
        driver.push_event(
            Duration::from_millis(3000),
            Event::Key(KeyEvent::new(
                KeyCode::Char('c'),
                KeyModifiers::CONTROL,
                KeyEventKind::Press,
            )),
        );
        run_with(&mut game, RunConfig::default(), terminal, driver).expect("the game runs");
        assert_eq!(game.len(), 1, "playing, not paused");
    }
}
