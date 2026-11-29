//! Assets by name with `vnce_assets`: a small room whose picture, tiles, level, text and
//! step sound are files in `examples/assets/files`.
//!
//! - The hero is a QOI picture, the tiles a PNG, the level and the message text files, the
//!   step a WAV sound (with the `audio` feature).
//! - Hot reload: edit any of the files while the example runs (draw on the tiles, move
//!   the walls in `levels/1.txt`, change the message) and it shows the change at once.
//!   A file that cannot be loaded leaves the old asset and shows the reason.
//! - `P` packs the folder into a pack in memory and reads the assets from it, as a
//!   shipped game would (`cargo run --example pack` writes such a pack to a file); `P`
//!   again goes back to the folder.
//!
//! Run with:
//!
//! ```sh
//! cargo run --example assets
//! cargo run --example assets --features audio        # with the step sound
//! VNCE_ASSETS=game.pack cargo run --example assets    # assets from a pack file
//! ```
//!
//! `←↑→↓` / `WASD`: move · `P`: folder / pack · `Esc` / `Q`: quit.

// Demo code converts freely between tiles, pixels and floats; every value stays far inside
// the target ranges.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "tile and pixel coordinates are small"
)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use vnce::vnce_assets::{AssetError, Assets, PackWriter};
use vnce::vnce_core::{Color, Rect, Style};
use vnce::vnce_raster::{BlitOptions, Canvas, PixelRect, Rgba};
use vnce::vnce_runtime::{Context, Game, RunConfig};
use vnce::vnce_term::{Event, Frame, KeyCode, KeyEventKind};

/// The example's own asset folder.
const FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/assets/files");
/// The size of a tile in pixels.
const TILE: u32 = 8;
/// How long a message on the status line stays.
const STATUS_TIME: Duration = Duration::from_secs(4);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // `VNCE_ASSETS` (a folder or a pack file) wins; otherwise the example's folder.
    let (assets, folder) = if std::env::var_os("VNCE_ASSETS").is_some() {
        (Assets::discover("assets")?, None)
    } else {
        (Assets::folder(FOLDER)?, Some(PathBuf::from(FOLDER)))
    };
    let mut demo = Demo::new(assets, folder)?;
    #[cfg(feature = "audio")]
    demo.sound.start();
    vnce::run(&mut demo, RunConfig::default())?;
    Ok(())
}

/// A level read from text: `#` is a wall, `@` the start, anything else floor.
#[derive(Debug, Clone, PartialEq)]
struct Level {
    width: u32,
    height: u32,
    walls: Vec<bool>,
    start: (u32, u32),
}

impl Level {
    fn parse(text: &str) -> Self {
        let rows: Vec<&str> = text.lines().filter(|line| !line.is_empty()).collect();
        let width = rows
            .iter()
            .map(|row| row.chars().count())
            .max()
            .unwrap_or(0);
        let width = u32::try_from(width).unwrap_or(0).max(1);
        let height = u32::try_from(rows.len()).unwrap_or(0).max(1);
        let mut walls = vec![false; (width * height) as usize];
        let mut start = (1, 1);
        for (y, row) in rows.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                let (x, y) = (x as u32, y as u32);
                match c {
                    '#' => walls[(y * width + x) as usize] = true,
                    '@' => start = (x, y),
                    _ => {}
                }
            }
        }
        Self {
            width,
            height,
            walls,
            start,
        }
    }

    fn is_wall(&self, x: u32, y: u32) -> bool {
        x >= self.width || y >= self.height || self.walls[(y * self.width + x) as usize]
    }
}

/// The step sound and the device it plays on (with the `audio` feature).
#[derive(Default)]
struct Sound {
    #[cfg(feature = "audio")]
    audio: Option<vnce::vnce_audio::Audio>,
    #[cfg(feature = "audio")]
    step: Option<vnce::vnce_audio::Sound>,
}

impl Sound {
    #[cfg(feature = "audio")]
    fn start(&mut self) {
        self.audio = vnce::vnce_audio::Audio::new().ok();
    }

    #[cfg_attr(not(feature = "audio"), allow(clippy::unused_self))]
    fn play_step(&self) {
        #[cfg(feature = "audio")]
        if let (Some(audio), Some(step)) = (&self.audio, &self.step) {
            audio.play(step);
        }
    }
}

struct Demo {
    assets: Assets,
    /// The folder the assets came from, if they came from a folder.
    folder: Option<PathBuf>,
    /// Whether the assets come from the pack made with `P`.
    packed: bool,
    hero: Arc<Canvas>,
    tiles: Arc<Canvas>,
    message: Arc<str>,
    level: Level,
    player: (u32, u32),
    sound: Sound,
    status: Option<(String, Color, Duration)>,
    /// The room in pixels, drawn again every frame.
    world: Canvas,
}

impl Demo {
    fn new(mut assets: Assets, folder: Option<PathBuf>) -> Result<Self, AssetError> {
        let level = Level::parse(&assets.text("levels/1")?);
        let mut demo = Self {
            hero: assets.image("hero")?,
            tiles: assets.image("tiles")?,
            message: assets.text("message")?,
            player: level.start,
            level,
            assets,
            folder,
            packed: false,
            sound: Sound::default(),
            status: None,
            world: Canvas::new(0, 0),
        };
        demo.load_sound();
        Ok(demo)
    }

    #[cfg_attr(not(feature = "audio"), allow(clippy::unused_self))]
    fn load_sound(&mut self) {
        #[cfg(feature = "audio")]
        {
            self.sound.step = self.assets.sound("step").ok();
        }
    }

    /// Takes every asset from the store again (after a reload or a new source). Assets
    /// that fail keep their old value.
    fn refresh(&mut self) -> Result<(), AssetError> {
        self.hero = self.assets.image("hero")?;
        self.tiles = self.assets.image("tiles")?;
        self.message = self.assets.text("message")?;
        let level = Level::parse(&self.assets.text("levels/1")?);
        if level != self.level {
            if level.is_wall(self.player.0, self.player.1) {
                self.player = level.start;
            }
            self.level = level;
        }
        self.load_sound();
        Ok(())
    }

    fn say(&mut self, text: String, color: Color) {
        self.status = Some((text, color, STATUS_TIME));
    }

    /// Switches between the folder and a pack made from it in memory.
    fn switch_source(&mut self) {
        let Some(folder) = self.folder.clone() else {
            self.say(
                "The assets come from VNCE_ASSETS; nothing to switch".to_owned(),
                Color::Yellow,
            );
            return;
        };
        let switched = if self.packed {
            Assets::folder(&folder).map(|assets| (assets, "the folder".to_owned()))
        } else {
            let mut writer = PackWriter::new();
            writer.add_folder(&folder).and_then(|count| {
                let bytes = writer.to_bytes();
                let size = bytes.len();
                Assets::from_pack(bytes)
                    .map(|assets| (assets, format!("a pack of {count} files, {size} bytes")))
            })
        };
        match switched {
            Ok((assets, what)) => {
                self.assets = assets;
                self.packed = !self.packed;
                match self.refresh() {
                    Ok(()) => self.say(format!("Now reading {what}"), Color::Green),
                    Err(error) => self.say(error.to_string(), Color::Red),
                }
            }
            Err(error) => self.say(error.to_string(), Color::Red),
        }
    }

    fn walk(&mut self, dx: i32, dy: i32) {
        let x = self.player.0.saturating_add_signed(dx);
        let y = self.player.1.saturating_add_signed(dy);
        if !self.level.is_wall(x, y) {
            self.player = (x, y);
            self.sound.play_step();
        }
    }

    /// Draws the room into `self.world`.
    fn draw_world(&mut self) {
        let level = &self.level;
        if (self.world.width(), self.world.height()) != (level.width * TILE, level.height * TILE) {
            self.world = Canvas::new(level.width * TILE, level.height * TILE);
        }
        // The tiles picture holds the wall, then the floor.
        let tile_count = (self.tiles.width() / TILE).max(1);
        for y in 0..level.height {
            for x in 0..level.width {
                let tile = if level.is_wall(x, y) {
                    0
                } else {
                    1.min(tile_count - 1)
                };
                let region = PixelRect::new((tile * TILE) as i32, 0, TILE, TILE);
                let (px, py) = ((x * TILE) as i32, (y * TILE) as i32);
                self.world
                    .blit_region(&self.tiles, region, px, py, BlitOptions::default());
            }
        }
        // The hero stands on its tile, centered and feet down.
        let hero = &self.hero;
        let x = (self.player.0 * TILE) as i32 + (TILE as i32 - hero.width() as i32) / 2;
        let y = ((self.player.1 + 1) * TILE) as i32 - hero.height() as i32;
        self.world.blit(hero, x, y, BlitOptions::default());
    }

    fn source_text(&self) -> String {
        if self.packed {
            "pack in memory · hot reload off".to_owned()
        } else if self.folder.is_some() {
            let reload = if self.assets.hot_reload() {
                "on"
            } else {
                "off"
            };
            format!("folder examples/assets/files · hot reload {reload}")
        } else {
            "VNCE_ASSETS".to_owned()
        }
    }
}

impl Game for Demo {
    fn event(&mut self, ctx: &mut Context, event: &Event) {
        let Event::Key(key) = event else {
            return;
        };
        if key.kind != KeyEventKind::Press {
            return;
        }
        match key.code {
            KeyCode::Esc | KeyCode::Char('q' | 'Q') => ctx.quit(),
            KeyCode::Left | KeyCode::Char('a' | 'A') => self.walk(-1, 0),
            KeyCode::Right | KeyCode::Char('d' | 'D') => self.walk(1, 0),
            KeyCode::Up | KeyCode::Char('w' | 'W') => self.walk(0, -1),
            KeyCode::Down | KeyCode::Char('s' | 'S') => self.walk(0, 1),
            KeyCode::Char('p' | 'P') => self.switch_source(),
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Context) {
        if let Some((_, _, left)) = &mut self.status {
            *left = left.saturating_sub(ctx.dt());
            if left.is_zero() {
                self.status = None;
            }
        }
        let reloaded = self.assets.reload_changed();
        if reloaded.is_empty() {
            return;
        }
        let refreshed = self.refresh();
        if let Some(error) = reloaded.errors().first() {
            self.say(error.to_string(), Color::Red);
        } else if let Err(error) = refreshed {
            self.say(error.to_string(), Color::Red);
        } else {
            self.say(
                format!("Reloaded: {}", reloaded.changed().join(", ")),
                Color::Green,
            );
        }
    }

    fn render(&mut self, _ctx: &Context, frame: &mut Frame<'_>) {
        let size = frame.area();
        let top = Style::new().fg(Color::Black).bg(Color::rgb(140, 200, 255));
        let buffer = frame.buffer_mut();
        buffer.set_style(Rect::new(0, 0, size.width, 1), top);
        buffer.set_string(0, 0, &format!(" Assets · {}", self.source_text()), top);
        buffer.set_string(1, 1, self.message.trim_end(), Style::new());
        let bottom = size.height.saturating_sub(1);
        if let Some((text, color, _)) = &self.status {
            buffer.set_string(1, bottom, text, Style::new().fg(*color).bold());
        } else {
            let help = "←↑→↓ / WASD: move · P: folder / pack · Esc / Q: quit";
            buffer.set_string(1, bottom, help, Style::new().dim());
        }

        self.draw_world();
        let area = Rect::new(0, 2, size.width, size.height.saturating_sub(3));
        present(frame, area, &self.world);
    }
}

/// Shows `world` as large as `area` allows with square pixels, nearest neighbour, centered.
fn present(frame: &mut Frame<'_>, area: Rect, world: &Canvas) {
    let (width, height) = frame.image_pixel_size(area);
    if width == 0 || height == 0 || world.width() == 0 || world.height() == 0 {
        return;
    }
    // How many screen pixels high a world pixel is, and how wide.
    let aspect = f64::from(frame.image_pixel_aspect());
    let scale = (f64::from(height) / f64::from(world.height()))
        .min(f64::from(width) * aspect / f64::from(world.width()));
    let shown_width = ((f64::from(world.width()) * scale / aspect) as u32).clamp(1, width);
    let shown_height = ((f64::from(world.height()) * scale) as u32).clamp(1, height);
    let mut big = Canvas::filled(width, height, Rgba::rgb(12, 10, 16));
    let (left, top) = ((width - shown_width) / 2, (height - shown_height) / 2);
    for y in 0..shown_height {
        let source_y = y * world.height() / shown_height;
        for x in 0..shown_width {
            let source_x = x * world.width() / shown_width;
            if let Some(color) = world.get(source_x, source_y) {
                big.pixel((left + x) as i32, (top + y) as i32, color);
            }
        }
    }
    frame.draw_image(area, &big);
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use vnce::vnce_assets::Assets;
    use vnce::vnce_runtime::{RunConfig, ScriptedDriver, run_with};
    use vnce::vnce_term::{
        Capabilities, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, Terminal, TestBackend,
    };

    use super::{Demo, FOLDER, Level};

    fn key(code: KeyCode) -> Event {
        Event::Key(KeyEvent {
            code,
            modifiers: KeyModifiers::NONE,
            kind: KeyEventKind::Press,
        })
    }

    /// Walks, switches to a pack and walks on, then quits.
    #[test]
    fn walks_and_switches_to_a_pack() {
        let mut driver = ScriptedDriver::new();
        let keys = [
            KeyCode::Right,
            KeyCode::Right,
            KeyCode::Down,
            KeyCode::Char('p'),
            KeyCode::Left,
            KeyCode::Up,
            // Into the wall: nothing happens.
            KeyCode::Up,
            KeyCode::Esc,
        ];
        for (i, code) in keys.into_iter().enumerate() {
            driver.push_event(Duration::from_millis(100 + 50 * i as u64), key(code));
        }
        let terminal =
            Terminal::new(TestBackend::new(80, 24), Capabilities::default()).expect("terminal");
        let assets = Assets::folder(FOLDER).expect("the example's assets");
        let mut demo = Demo::new(assets, Some(FOLDER.into())).expect("assets load");
        assert_eq!(demo.player, (1, 1));
        run_with(&mut demo, RunConfig::default(), terminal, driver).expect("the example runs");
        assert!(demo.packed);
        assert_eq!(demo.player, (2, 1));
        assert!(demo.source_text().starts_with("pack"));
    }

    #[test]
    fn levels_read_walls_and_the_start() {
        let level = Level::parse("###\n#@.\n\n#");
        assert_eq!((level.width, level.height, level.start), (3, 3, (1, 1)));
        assert!(level.is_wall(0, 0) && !level.is_wall(2, 1) && level.is_wall(3, 1));
        // Short rows are floor to the right.
        assert!(!level.is_wall(1, 2));
    }
}
